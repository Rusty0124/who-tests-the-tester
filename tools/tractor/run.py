#!/usr/bin/env python3
"""TRACTOR uninitialised-memory check: build each executable case twice and run every vector
A1, A2, B1, B2. Writes one JSONL record per vector; see BENCHMARK.md for the pre-registration."""
import argparse, base64, hashlib, json, os, pathlib, re, shutil, subprocess, sys, tempfile, time

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent
BATTERIES = ("B01_synthetic", "B02_synthetic")
FILL = {"zero": "zero", "pattern": "pattern"}
ENV_FIXED = ("PATH", "TZ", "LANG", "LC_ALL")


def sha(b):
    return hashlib.sha256(b).hexdigest()


def obs(run, with_stderr=False):
    d = {"stdout": run["stdout_sha"], "rc": run["rc"], "files": run["files"]}
    if with_stderr:
        d["stderr"] = run["stderr_sha"]
    return d


def build_shim(out):
    src = HERE / "heap_shim.c"
    so = out / "libtractorheap.so"
    cmd = ["clang", "-shared", "-fPIC", "-O2", "-o", str(so), str(src), "-ldl"]
    p = subprocess.run(cmd, capture_output=True, text=True)
    if p.returncode != 0:
        raise SystemExit("shim build failed: " + p.stderr)
    return so


def build_program(case, variant, outbin, extra_include=None):
    src = case / "test_case" / "src"
    sources = sorted(str(x) for x in src.rglob("*.c"))
    if not sources:
        return False, "no .c files"
    incs = ["-I", str(src)]
    if (case / "test_case" / "include").is_dir():
        incs += ["-I", str(case / "test_case" / "include")]
    if extra_include:
        incs += ["-I", str(extra_include)]
    cmd = (["clang", "-O1", "-g", "-fno-omit-frame-pointer",
            "-ftrivial-auto-var-init=" + variant] + incs + sources + ["-o", str(outbin), "-lm"])
    p = subprocess.run(cmd, capture_output=True, text=True)
    if p.returncode != 0:
        return False, p.stderr.strip()[-800:]
    return True, ""


def run_once(binary, shim, fill, vector, timeout=10):
    tmp = pathlib.Path(tempfile.mkdtemp(prefix="tractor-run-"))
    cwd = tmp / "cwd"
    home = tmp / "home"
    cwd.mkdir()
    home.mkdir()
    env = {"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "TZ": "UTC", "LANG": "C",
           "LC_ALL": "C", "HOME": str(home), "LD_PRELOAD": str(shim), "TRACTOR_FILL": fill}
    for k, v in (vector.get("env") or {}).items():
        env[str(k)] = str(v)
    argv = [str(binary)] + [str(x) for x in (vector.get("argv") or [])]
    stdin = (vector.get("stdin") or "").encode()
    t0 = time.time()
    try:
        p = subprocess.run(argv, input=stdin, cwd=cwd, env=env, timeout=timeout,
                           stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        rc, out, err = p.returncode, p.stdout, p.stderr
    except subprocess.TimeoutExpired as e:
        rc = 124
        out = e.stdout or b""
        err = e.stderr or b""
    files = {}
    for f in sorted(cwd.rglob("*")):
        if f.is_file():
            rel = str(f.relative_to(cwd))
            data = f.read_bytes()
            files[rel] = {"sha256": sha(data), "size": len(data)}
    seconds = round(time.time() - t0, 3)
    shutil.rmtree(tmp, ignore_errors=True)
    return {"rc": rc, "stdout_sha": sha(out), "stderr_sha": sha(err),
            "stdout_len": len(out), "stderr_len": len(err), "files": files,
            "seconds": seconds, "_stdout": out, "_stderr": err}


def expected_match(run, vector):
    if run["rc"] != int(vector.get("rc", 0)):
        return False
    for key, attr in (("stdout", "_stdout"), ("stderr", "_stderr")):
        spec = vector.get(key)
        if spec is None:
            continue
        pat = spec.get("pattern", "")
        text = run[attr].decode("utf-8", "replace")
        if spec.get("is_regex"):
            if re.search(pat, text) is None:
                return False
        elif text != pat:
            return False
    return True


def first_diff(a, b):
    if a == b:
        return None
    n = min(len(a), len(b))
    i = 0
    while i < n and a[i] == b[i]:
        i += 1
    return {"offset": i, "a_hex": a[i:i + 16].hex(), "b_hex": b[i:i + 16].hex(),
            "a_len": len(a), "b_len": len(b)}


def one_vector(case_name, vector_path, vector, bin_a, bin_b, shim):
    tagged = "has_ub" in vector
    rec = {"program": case_name, "vector": str(vector_path), "tagged": tagged,
           "status": "ok", "flag": None, "nondeterministic": None, "stderr_only": None,
           "match_a": None, "match_b": None, "runs": {}, "first_diff": None}
    try:
        a1 = run_once(bin_a, shim, "zero", vector)
        a2 = run_once(bin_a, shim, "zero", vector)
        b1 = run_once(bin_b, shim, "pattern", vector)
        b2 = run_once(bin_b, shim, "pattern", vector)
    except OSError as e:
        rec["status"] = "run_error"
        rec["error"] = str(e)
        return rec
    for k, r in (("A1", a1), ("A2", a2), ("B1", b1), ("B2", b2)):
        rec["runs"][k] = {x: r[x] for x in ("rc", "stdout_sha", "stderr_sha", "stdout_len",
                                            "stderr_len", "files", "seconds")}
    nondet = obs(a1, True) != obs(a2, True) or obs(b1, True) != obs(b2, True)
    rec["nondeterministic"] = nondet
    if nondet:
        rec["status"] = "nondeterministic"
        return rec
    flag = obs(a1) != obs(b1)
    rec["flag"] = flag
    rec["stderr_only"] = (not flag) and a1["stderr_sha"] != b1["stderr_sha"]
    rec["match_a"] = expected_match(a1, vector)
    rec["match_b"] = expected_match(b1, vector)
    if flag and a1["_stdout"] != b1["_stdout"]:
        rec["first_diff"] = first_diff(a1["_stdout"], b1["_stdout"])
    return rec


def control(name, src, shim, out):
    res = {"name": name}
    bins = {}
    for variant in ("zero", "pattern"):
        b = out / ("control_" + name + "_" + variant)
        p = subprocess.run(["clang", "-O1", "-g", "-fno-omit-frame-pointer",
                            "-ftrivial-auto-var-init=" + variant, str(src), "-o", str(b)])
        if p.returncode != 0:
            res["error"] = "build failed"
            return res
        bins[variant] = b
    a = run_once(bins["zero"], shim, "zero", {})
    b = run_once(bins["pattern"], shim, "pattern", {})
    res["a_stdout"] = a["_stdout"].decode("utf-8", "replace").strip()
    res["b_stdout"] = b["_stdout"].decode("utf-8", "replace").strip()
    res["flag"] = obs(a) != obs(b)
    return res


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--corpus", default="/tmp/tractor-corpus")
    ap.add_argument("--out", default=str(ROOT / "evidence" / "tractor"))
    ap.add_argument("--controls-only", action="store_true")
    args = ap.parse_args()
    corpus = pathlib.Path(args.corpus).resolve()
    out = pathlib.Path(args.out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    commit = subprocess.run(["git", "-C", str(corpus), "rev-parse", "HEAD"],
                            capture_output=True, text=True).stdout.strip()
    clang_v = subprocess.run(["clang", "--version"], capture_output=True, text=True).stdout.splitlines()[0]
    shim = build_shim(out)

    controls = [
        control("toy_uninit", HERE / "controls" / "toy_uninit.c", shim, out),
        control("toy_clean", HERE / "controls" / "toy_clean.c", shim, out),
    ]
    (out / "controls.json").write_text(json.dumps({"clang": clang_v, "controls": controls}, indent=2) + "\n")
    ok = controls[0].get("flag") is True and controls[1].get("flag") is False
    print(json.dumps({"controls": controls, "ok": ok}, indent=1))
    if not ok:
        print("CONTROLS FAILED: STOP", file=sys.stderr)
        return 2
    if args.controls_only:
        return 0

    recs = []
    cases = 0
    build_failed = 0
    for bat in BATTERIES:
        bdir = corpus / "Public-Tests" / bat
        if not bdir.is_dir():
            continue
        for case in sorted(c for c in bdir.iterdir() if c.is_dir()):
            if not (case / "test_case" / "src" / "main.c").exists():
                continue
            cases += 1
            name = bat + "/" + case.name
            bin_a = out / ".bins" / (name.replace("/", "_") + "_a")
            bin_b = out / ".bins" / (name.replace("/", "_") + "_b")
            bin_a.parent.mkdir(parents=True, exist_ok=True)
            oka, erra = build_program(case, "zero", bin_a)
            okb, errb = build_program(case, "pattern", bin_b)
            for vp in sorted((case / "test_vectors").glob("*.json")):
                try:
                    vec = json.loads(vp.read_text())
                except Exception as e:
                    recs.append({"program": name, "vector": str(vp), "status": "bad_json", "error": str(e)})
                    continue
                if not isinstance(vec, dict):
                    recs.append({"program": name, "vector": str(vp), "status": "bad_json"})
                    continue
                if not oka or not okb:
                    build_failed += 1
                    recs.append({"program": name, "vector": str(vp), "tagged": "has_ub" in vec,
                                 "status": "build_failed", "error": (erra or errb)[-500:]})
                    continue
                recs.append(one_vector(name, vp, vec, bin_a, bin_b, shim))
    raw = out / ("raw_" + commit + ".jsonl")
    with raw.open("w") as f:
        for r in recs:
            f.write(json.dumps(r) + "\n")
    log = out / ("run_" + commit + ".log")
    log.write_text("corpus %s\nclang %s\ncases %d\nrecords %d\nbuild_failed %d\nstarted %s\n" %
                   (commit, clang_v, cases, len(recs), build_failed, time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())))
    print(json.dumps({"raw": str(raw), "records": len(recs), "cases": cases,
                      "build_failed": build_failed, "corpus": commit}, indent=1))
    return 0


if __name__ == "__main__":
    sys.exit(main())
