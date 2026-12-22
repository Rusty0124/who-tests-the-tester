#!/usr/bin/env python3
"""TRACTOR run 2: T1 driver naming, T2 scope. Writes new raw/summary; stops on T2 conditions."""
import hashlib, json, os, pathlib, re, shutil, subprocess, sys, tempfile, time

ROOT = pathlib.Path(__file__).resolve().parent.parent.parent
HERE = pathlib.Path(__file__).resolve().parent
CORPUS = pathlib.Path("/tmp/tractor-corpus")
OUT = ROOT / "evidence" / "tractor"
BATTERIES = ("B01_synthetic", "B02_synthetic")
COMMIT = "37960ee08a7c644ee66e29855eca33903f702e67"
MACRO = {"macrodepth_add_5": ("add", "5"), "macrodepth_mul_4": ("mul", "4"),
         "macrodepth_sub_6": ("sub", "6")}
ADDED = set(MACRO) | {"container_of"}
UNSTABLE = {
    ("B01_synthetic/009_stack_buffer_overflow",
     "/tmp/tractor-corpus/Public-Tests/B01_synthetic/009_stack_buffer_overflow/test_vectors/test09_overflow_int2.json"),
    ("B02_synthetic/strcpy",
     "/tmp/tractor-corpus/Public-Tests/B02_synthetic/strcpy/test_vectors/61.json"),
    ("B01_synthetic/015_return_stack_buffer",
     "/tmp/tractor-corpus/Public-Tests/B01_synthetic/015_return_stack_buffer/test_vectors/bad.json"),
}


def sha(b):
    return hashlib.sha256(b).hexdigest()


def obs(run, stderr=False):
    d = {"stdout": run["stdout_sha"], "rc": run["rc"], "files": run["files"]}
    if stderr:
        d["stderr"] = run["stderr_sha"]
    return d


def build_shim(work):
    so = work / "libtractorheap.so"
    p = subprocess.run(["clang", "-shared", "-fPIC", "-O2", "-o", str(so),
                        str(HERE / "heap_shim.c"), "-ldl"], capture_output=True, text=True)
    if p.returncode != 0:
        raise SystemExit("shim build failed: " + p.stderr)
    return so


def sources_for(case):
    src = case / "test_case" / "src"
    if case.name in MACRO:
        return [src / "mdcore.c", src / "mdmain.c"]
    if case.name == "container_of":
        return [src / "container_of.c"]
    return sorted(src.rglob("*.c"))


def build(case, variant, work, flags):
    src = case / "test_case" / "src"
    outdir = work / case.name / variant
    outdir.mkdir(parents=True, exist_ok=True)
    outbin = outdir / "driver"
    incs = ["-I", str(src)]
    if (case / "test_case" / "include").is_dir():
        incs += ["-I", str(case / "test_case" / "include")]
    cmd = ["clang", "-O1", "-g", "-fno-omit-frame-pointer",
           "-ftrivial-auto-var-init=" + variant,
           *flags, *incs, *map(str, sources_for(case)),
           "-o", str(outbin), "-lm"]
    p = subprocess.run(cmd, capture_output=True, text=True)
    return (p.returncode == 0, p.stderr[-1000:], outbin, cmd)


def control(name, src, shim, work):
    res = {"name": name}
    bins = {}
    for variant in ("zero", "pattern"):
        d = work / "controls" / name / variant
        d.mkdir(parents=True, exist_ok=True)
        b = d / "driver"
        p = subprocess.run(["clang", "-O1", "-g", "-fno-omit-frame-pointer",
                            "-ftrivial-auto-var-init=" + variant, str(src), "-o", str(b)],
                           capture_output=True, text=True)
        if p.returncode != 0:
            res["error"] = p.stderr[-500:]
            return res
        bins[variant] = b
    a = run_once(bins["zero"], shim, "zero", {})
    b = run_once(bins["pattern"], shim, "pattern", {})
    res["a_stdout"] = a["_stdout"].decode("utf-8", "replace").strip()
    res["b_stdout"] = b["_stdout"].decode("utf-8", "replace").strip()
    res["flag"] = obs(a) != obs(b)
    return res


def run_once(binary, shim, fill, vector):
    tmp = pathlib.Path(tempfile.mkdtemp(prefix="tractor2-"))
    cwd, home = tmp / "cwd", tmp / "home"
    cwd.mkdir(); home.mkdir()
    dst = cwd / "driver"
    shutil.copy2(binary, dst)
    os.chmod(dst, 0o755)
    env = {"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "TZ": "UTC", "LANG": "C",
           "LC_ALL": "C", "HOME": str(home), "LD_PRELOAD": str(shim), "TRACTOR_FILL": fill}
    for k, v in (vector.get("env") or {}).items():
        env[str(k)] = str(v)
    argv = ["./driver"] + [str(x) for x in (vector.get("argv") or [])]
    stdin = (vector.get("stdin") or "").encode()
    try:
        p = subprocess.run(argv, input=stdin, cwd=cwd, env=env, timeout=10,
                           stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        rc, out, err = p.returncode, p.stdout, p.stderr
    except subprocess.TimeoutExpired as e:
        rc, out, err = 124, e.stdout or b"", e.stderr or b""
    files = {}
    for f in sorted(cwd.rglob("*")):
        if f.is_file() and f.name != "driver":
            data = f.read_bytes()
            files[str(f.relative_to(cwd))] = {"sha256": sha(data), "size": len(data)}
    shutil.rmtree(tmp, ignore_errors=True)
    return {"rc": rc, "stdout_sha": sha(out), "stderr_sha": sha(err),
            "stdout_len": len(out), "stderr_len": len(err), "files": files,
            "_stdout": out, "_stderr": err}


def expected(run, vector):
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
    n = min(len(a), len(b)); i = 0
    while i < n and a[i] == b[i]:
        i += 1
    return {"offset": i, "a_hex": a[i:i+16].hex(), "b_hex": b[i:i+16].hex(),
            "a_len": len(a), "b_len": len(b)}


def bucket(rec):
    if rec.get("status") != "ok":
        return rec.get("status")
    if rec.get("flag"):
        return "flagged_and_tagged" if rec.get("tagged") else "flagged_not_tagged"
    return "tagged_not_flagged" if rec.get("tagged") else "neither"


def one(case_name, vp, vec, bin_a, bin_b, shim, flags):
    tagged = "has_ub" in vec
    rec = {"program": case_name, "vector": str(vp), "tagged": tagged, "status": "ok",
           "flag": None, "nondeterministic": None, "stderr_only": None,
           "match_a": None, "match_b": None, "runs": {}, "first_diff": None,
           "flags": flags}
    a1 = run_once(bin_a, shim, "zero", vec)
    a2 = run_once(bin_a, shim, "zero", vec)
    b1 = run_once(bin_b, shim, "pattern", vec)
    b2 = run_once(bin_b, shim, "pattern", vec)
    for k, r in (("A1", a1), ("A2", a2), ("B1", b1), ("B2", b2)):
        rec["runs"][k] = {x: r[x] for x in ("rc", "stdout_sha", "stderr_sha", "stdout_len",
                                            "stderr_len", "files")}
    nondet = obs(a1, True) != obs(a2, True) or obs(b1, True) != obs(b2, True)
    rec["nondeterministic"] = nondet
    if nondet:
        rec["status"] = "nondeterministic"
    else:
        rec["flag"] = obs(a1) != obs(b1)
        rec["stderr_only"] = (not rec["flag"]) and a1["stderr_sha"] != b1["stderr_sha"]
        rec["match_a"] = expected(a1, vec)
        rec["match_b"] = expected(b1, vec)
        if rec["flag"] and a1["_stdout"] != b1["_stdout"]:
            rec["first_diff"] = first_diff(a1["_stdout"], b1["_stdout"])
    rec["bucket"] = bucket(rec)
    return rec


def counts(recs):
    c = {"flagged_and_tagged": 0, "flagged_not_tagged": 0, "tagged_not_flagged": 0,
         "neither": 0, "nondeterministic": 0, "build_failed": 0, "bad_json": 0,
         "stderr_only": 0, "untagged_expected_one_build": 0}
    for r in recs:
        b = r.get("bucket") or bucket(r)
        if b in c:
            c[b] += 1
        if r.get("stderr_only"):
            c["stderr_only"] += 1
        if (not r.get("tagged")) and r.get("status") == "ok" and r.get("match_a") != r.get("match_b"):
            c["untagged_expected_one_build"] += 1
    return c


def main():
    if subprocess.run(["git", "-C", str(CORPUS), "rev-parse", "HEAD"],
                      capture_output=True, text=True).stdout.strip() != COMMIT:
        raise SystemExit("corpus commit mismatch: STOP")
    st = subprocess.run(["git", "-C", str(ROOT), "status", "--porcelain", "--", "tools/tractor"],
                       capture_output=True, text=True)
    if st.stdout.strip():
        raise SystemExit("tools/tractor dirty: STOP\n" + st.stdout)
    harness = subprocess.run(["git", "-C", str(ROOT), "rev-parse", "HEAD"],
                             capture_output=True, text=True).stdout.strip()
    clang_v = subprocess.run(["clang", "--version"], capture_output=True, text=True).stdout.splitlines()[0]
    work = pathlib.Path(tempfile.mkdtemp(prefix="tractor2-work-"))
    shim = build_shim(work)
    controls = [control("toy_uninit", HERE / "controls" / "toy_uninit.c", shim, work),
                control("toy_clean", HERE / "controls" / "toy_clean.c", shim, work)]
    if controls[0].get("flag") is not True or controls[1].get("flag") is not False:
        print(json.dumps({"STOP": "controls", "controls": controls}, indent=1))
        return 2
    cases = []
    for bat in BATTERIES:
        for case in sorted((CORPUS / "Public-Tests" / bat).iterdir()):
            if not case.is_dir():
                continue
            if (case / "test_case/src/main.c").exists() or case.name in ADDED:
                cases.append(case)
    recs = []
    build_fail = []
    for case in cases:
        name = case.parts[-2] + "/" + case.name
        flags = []
        if case.name in MACRO:
            op, rep = MACRO[case.name]
            flags = ["-DOP=" + op, "-DREPEAT=" + rep]
        oka, erra, ba, cmda = build(case, "zero", work, flags)
        okb, errb, bb, cmdb = build(case, "pattern", work, flags)
        if not oka or not okb:
            build_fail.append({"program": name, "error": (erra or errb)[-800:]})
            for vp in sorted((case / "test_vectors").glob("*.json")):
                recs.append({"program": name, "vector": str(vp), "status": "build_failed",
                             "tagged": False, "bucket": "build_failed", "flags": " ".join(flags)})
            continue
        for vp in sorted((case / "test_vectors").glob("*.json")):
            try:
                vec = json.loads(vp.read_text())
            except Exception as e:
                recs.append({"program": name, "vector": str(vp), "status": "bad_json",
                             "bucket": "bad_json", "error": str(e), "flags": " ".join(flags)})
                continue
            if not isinstance(vec, dict):
                recs.append({"program": name, "vector": str(vp), "status": "bad_json",
                             "bucket": "bad_json", "flags": " ".join(flags)})
                continue
            recs.append(one(name, vp, vec, ba, bb, shim, " ".join(flags)))
    old = {}
    for l in (OUT / ("raw_" + COMMIT + ".jsonl")).read_text().splitlines():
        if l.strip():
            r = json.loads(l); old[(r["program"], r["vector"])] = r
    oldb = {k: (bucket(v) if v.get("status") == "ok" else v.get("status")) for k, v in old.items()}
    newb = {(r["program"], r["vector"]): r.get("bucket") for r in recs}
    primary = {"flagged_and_tagged", "flagged_not_tagged", "tagged_not_flagged", "neither"}
    stops = []
    for k, ob in oldb.items():
        nb = newb.get(k)
        if nb is None:
            continue
        if k in UNSTABLE:
            continue
        if ob in primary or nb in primary:
            if ob != nb:
                stops.append({"kind": "primary_bucket", "program": k[0], "vector": k[1],
                              "old": ob, "new": nb})
    for b in build_fail:
        stops.append({"kind": "added_build_failed", **b})
    macro_names = {b + "/" + n for b in BATTERIES for n in MACRO}
    for r in recs:
        if r["program"] in macro_names:
            if r.get("status") != "ok" or r.get("match_a") is not True or r.get("match_b") is not True:
                stops.append({"kind": "macrodepth_expected", "program": r["program"],
                              "vector": r["vector"], "status": r.get("status"),
                              "match_a": r.get("match_a"), "match_b": r.get("match_b")})
    raw = work / ("raw2_" + COMMIT + ".jsonl")
    with raw.open("w") as f:
        for r in recs:
            f.write(json.dumps(r) + "\n")
    if stops:
        print(json.dumps({"STOP": stops, "raw_tmp": str(raw)}, indent=1))
        return 2
    oldc = counts([{**v, "bucket": oldb[k]} for k, v in old.items()])
    newc = counts(recs)
    changed = []
    for k, v in old.items():
        nb = newb.get(k)
        if nb != oldb[k] or v.get("stderr_only") != next((r.get("stderr_only") for r in recs if (r["program"], r["vector"]) == k), None):
            pass
    new_by = {(r["program"], r["vector"]): r for r in recs}
    unstable = []
    for k in sorted(UNSTABLE):
        o, n = old.get(k), new_by.get(k)
        unstable.append({"program": k[0], "vector": k[1],
                         "old_bucket": oldb.get(k), "new_bucket": (n or {}).get("bucket"),
                         "old": {f: (o or {}).get(f) for f in ("stderr_only", "match_a", "match_b")},
                         "new": {f: (n or {}).get(f) for f in ("stderr_only", "match_a", "match_b")}})
    for k, v in old.items():
        n = new_by.get(k)
        if not n:
            continue
        fields = {}
        if oldb[k] != n["bucket"]:
            fields["bucket"] = [oldb[k], n["bucket"]]
        for f in ("stderr_only", "match_a", "match_b"):
            if v.get(f) != n.get(f):
                fields[f] = [v.get(f), n.get(f)]
        if fields:
            changed.append({"program": k[0], "vector": k[1], "changes": fields})
    new_vectors = [{"program": r["program"], "vector": r["vector"], "bucket": r["bucket"]}
                   for r in recs if (r["program"], r["vector"]) not in old]
    cases_new = len({r["program"] for r in recs if r["status"] != "bad_json"})
    summary = {"corpus_commit": COMMIT, "run1_raw": "raw_" + COMMIT + ".jsonl",
               "run2_raw": "raw2_" + COMMIT + ".jsonl",
               "clang": clang_v, "harness_sha": harness, "controls": controls,
               "run_log": "run2_" + COMMIT + ".log",
               "old": oldc, "new": newc, "changed": changed, "unstable": unstable,
               "new_vectors": new_vectors, "totals": {"cases": cases_new, "vectors": len(recs)}}
    OUT.mkdir(parents=True, exist_ok=True)
    shutil.copy2(raw, OUT / ("raw2_" + COMMIT + ".jsonl"))
    (OUT / "summary2.json").write_text(json.dumps(summary, indent=2) + "\n")
    lines = ["# TRACTOR run 2", "",
             "Corpus commit: " + COMMIT, "",
             "Old primary: " + json.dumps({k: oldc[k] for k in ("flagged_and_tagged", "flagged_not_tagged", "tagged_not_flagged", "neither")}),
             "New primary: " + json.dumps({k: newc[k] for k in ("flagged_and_tagged", "flagged_not_tagged", "tagged_not_flagged", "neither")}),
             "", "Old aux: " + json.dumps({k: oldc[k] for k in ("nondeterministic", "build_failed", "stderr_only", "untagged_expected_one_build")}),
             "New aux: " + json.dumps({k: newc[k] for k in ("nondeterministic", "build_failed", "stderr_only", "untagged_expected_one_build")}),
             "", "Totals: " + json.dumps(summary["totals"]), "",
             "## Unstable (known, excluded from primary stop)"]
    for u in unstable:
        lines.append(json.dumps(u))
    (OUT / "summary2.md").write_text("\n".join(lines) + "\n")
    (OUT / ("run2_" + COMMIT + ".log")).write_text(
        "corpus " + COMMIT + "\nclang " + clang_v + "\nharness " + harness +
        "\ntools/tractor clean\ncontrols " + json.dumps(controls) + "\n")
    (OUT / "RUN2_SUPERSEDES_RUN1.md").write_text(
        "# Run 2 supersedes run 1 auxiliary counts\n\n"
        "Run 1 stays published as run 1. Run 2 uses the T1 driver naming; its auxiliary counts "
        "(stderr_only, match_a, match_b) supersede run 1. Primary counts are recomputed from "
        "raw2_" + COMMIT + ".jsonl. See summary2.json/md.\n")
    print(json.dumps({"old": oldc, "new": newc, "changed": changed,
                      "new_vectors": len(new_vectors), "totals": summary["totals"]}, indent=1))
    return 0


if __name__ == "__main__":
    sys.exit(main())
