#!/usr/bin/env python3
"""Run 3: TRACTOR library-case uninitialised-memory check (Amendment T5).

Builds both zero/pattern libraries with injected CMake flags, builds each corpus
runner with the pinned 1.94.1 toolchain, runs A1/A2/B1/B2 with the heap shim in a
fresh cwd/HOME, and writes one raw JSONL record per case, vector and variant.

Gates (T5): clean tools/tractor tree; control library must flag uninit and not flag
clean; any build failure aborts the whole run. A partial run writes no summary.
"""
import argparse, hashlib, json, os, pathlib, re, shutil, subprocess, sys, time, tomllib

ROOT = pathlib.Path(__file__).resolve().parent.parent.parent
CORPUS = pathlib.Path("/tmp/tractor-corpus")
COMMIT = "37960ee08a7c644ee66e29855eca33903f702e67"
BATTERIES = ("B01_synthetic", "B02_synthetic")
OUTDIR = ROOT / "evidence" / "tractor"
FLAGS = "-O1 -g -fno-omit-frame-pointer -ftrivial-auto-var-init={}"


def sha256_bytes(b):
    return hashlib.sha256(b).hexdigest()


def sha256_file(p):
    h = hashlib.sha256()
    with open(p, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def run(cmd, cwd, env=None, timeout=120):
    e = dict(os.environ) if env is None else env
    try:
        p = subprocess.run(cmd, cwd=str(cwd), env=e, stdout=subprocess.PIPE,
                           stderr=subprocess.PIPE, timeout=timeout)
        return p.returncode, p.stdout.decode("utf-8", "replace"), p.stderr.decode("utf-8", "replace"), False
    except subprocess.TimeoutExpired as ex:
        return None, (ex.stdout or b"").decode("utf-8", "replace"), (ex.stderr or b"").decode("utf-8", "replace"), True


def git(*args, cwd=ROOT):
    return subprocess.run(["git", "-C", str(cwd), *args], capture_output=True, text=True)


def extract_state(stdout):
    start = stdout.find("LibRunOutput {\n")
    if start < 0:
        start = 0 if stdout.startswith("LibRunOutput {\n") else -1
    if start < 0:
        return None
    m = re.search(r"(?m)^    timed_out:", stdout[start:])
    if not m:
        return None
    return stdout[start:start + m.start()]


def harness_error(r):
    if r.get("verdict") is None:
        return True
    e = r.get("exit")
    return isinstance(e, int) and (e < 0 or e in (4, 5, 101))


def norm_console(text):
    return "\n".join(l for l in text.splitlines()
                     if not re.match(r'^From ".*/test_vectors/.*" got JSON:', l))


def snapshot(cwd):
    out = []
    for p in sorted(pathlib.Path(cwd).rglob("*")):
        if p.is_file():
            rel = p.relative_to(cwd).as_posix()
            out.append([rel, p.stat().st_size, sha256_file(p)])
    return out


def cmake_build(tree, variant, work_case):
    inc = []
    tcase = tree / "test_case"
    cmd = ["cmake", "-S", str(tcase), "-B", str(tree / "build-ninja"), "-G", "Ninja",
           "-DCMAKE_C_COMPILER=clang", "-DCMAKE_BUILD_TYPE=",
           "-DCMAKE_C_FLAGS=" + FLAGS.format(variant),
           "-DCMAKE_EXPORT_COMPILE_COMMANDS=ON"]
    rc, so, se, _ = run(cmd, work_case)
    if rc != 0:
        return False, cmd, so, se
    rc, so, se, _ = run(["cmake", "--build", str(tree / "build-ninja")], work_case)
    if rc != 0:
        return False, cmd + ["--build"], so, se
    return True, cmd, so, se


def build_control(work):
    ctl = ROOT / "tools" / "tractor" / "controls_lib"
    env = dict(os.environ, RUSTUP_TOOLCHAIN="1.94.1",
               CARGO_TARGET_DIR=str(work / "ctl-target"))
    rc, so, se, _ = run(["cargo", "build", "--release"], ctl, env=env, timeout=600)
    if rc != 0:
        raise SystemExit("GATE FAILED: control runners did not build:\n" + se[-2000:])
    bins = {
        "uninit": work / "ctl-target" / "release" / "_ctl_uninit_cando_librunner",
        "clean": work / "ctl-target" / "release" / "_ctl_clean_cando_librunner",
    }
    states = {}
    for variant in ("zero", "pattern"):
        tree = work / "gate" / variant
        if tree.exists():
            shutil.rmtree(tree)
        tree.mkdir(parents=True)
        shutil.copytree(ctl / "case" / "test_case", tree / "test_case")
        shutil.copytree(ctl / "case" / "test_vectors", tree / "test_vectors")
        ok, cmd, so, se = cmake_build(tree, variant, tree)
        if not ok:
            raise SystemExit("GATE FAILED: control library did not build (" + variant + "):\n" + se[-2000:])
        for name in ("uninit", "clean"):
            vec = f"{name}.json"
            cwd = work / "gate" / "runs" / variant / name / "cwd"
            home = work / "gate" / "runs" / variant / name / "home"
            cwd.mkdir(parents=True, exist_ok=True); home.mkdir(parents=True, exist_ok=True)
            env2 = {"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "TZ": "UTC", "LANG": "C",
                    "LC_ALL": "C", "HOME": str(home), "LD_PRELOAD": str(work / "libtractorheap.so"),
                    "TRACTOR_FILL": variant}
            report = work / "gate" / "runs" / variant / name / "report.json"
            rc, so, se, _ = run([str(bins[name]), "-l", "verbose", "-t", str(tree),
                                 "-o", str(report), "-v", vec, "lib"], cwd, env2, timeout=60)
            st = extract_state(so)
            m = re.search(r"value: (-?\d+)", st or "")
            if not m:
                raise SystemExit(f"GATE FAILED: control {name} {variant} produced no state (rc={rc})\n{se[-1000:]}")
            states[(name, variant)] = int(m.group(1))
    ok = (states[("uninit", "zero")] == 0 and states[("uninit", "pattern")] != 0
          and states[("clean", "zero")] == 42 and states[("clean", "pattern")] == 42)
    print("control states:", {f"{k[0]}/{k[1]}": v for k, v in states.items()}, flush=True)
    if not ok:
        raise SystemExit("GATE FAILED: library control did not flag uninit / did flag clean")
    return True


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--corpus", default=str(CORPUS))
    ap.add_argument("--work", default="/tmp/tractor-run3")
    ap.add_argument("--out", default=str(OUTDIR))
    ap.add_argument("--limit", type=int, default=0, help="dev only: first N cases")
    ap.add_argument("--dev-out", default="", help="dev only: write raw here, skip summary gate")
    args = ap.parse_args()
    corpus = pathlib.Path(args.corpus)
    work = pathlib.Path(args.work)
    out = pathlib.Path(args.out)

    # Gate 2: clean tools/tractor tree
    dirty = git("status", "--porcelain", "--", "tools/tractor").stdout.strip()
    if dirty:
        raise SystemExit("GATE FAILED: tools/tractor is dirty:\n" + dirty)
    harness_sha = git("rev-parse", "HEAD").stdout.strip()
    corpus_sha = git("rev-parse", "HEAD", cwd=corpus).stdout.strip()
    if corpus_sha != COMMIT:
        raise SystemExit(f"GATE FAILED: corpus HEAD {corpus_sha} != {COMMIT}")

    work.mkdir(parents=True, exist_ok=True)
    out.mkdir(parents=True, exist_ok=True)

    # heap shim
    shim = work / "libtractorheap.so"
    rc, so, se, _ = run(["clang", "-shared", "-fPIC", "-O2", "-o", str(shim),
                         str(ROOT / "tools" / "tractor" / "heap_shim.c"), "-ldl"], work)
    if rc != 0:
        raise SystemExit("GATE FAILED: heap shim did not build:\n" + se)
    clang_v = subprocess.run(["clang", "--version"], capture_output=True, text=True).stdout.splitlines()[0]
    rustc_v = subprocess.run(["rustup", "run", "1.94.1", "rustc", "--version"],
                             capture_output=True, text=True).stdout.strip()

    # Gate 1: library control
    build_control(work)

    cases = []
    for battery in BATTERIES:
        bdir = corpus / "Public-Tests" / battery
        for c in sorted(bdir.iterdir()):
            if c.is_dir() and c.name.endswith("_lib"):
                cases.append((battery, c))
    if args.limit:
        cases = cases[:args.limit]

    raw_path = pathlib.Path(args.dev_out) if args.dev_out else (out / f"raw3_{COMMIT}.jsonl")
    tmp = raw_path.with_suffix(".jsonl.tmp")
    fh = open(tmp, "w", encoding="utf-8")
    nvec = 0
    target_dir = work / "target"
    runner_env = dict(os.environ, RUSTUP_TOOLCHAIN="1.94.1", CARGO_TARGET_DIR=str(target_dir))

    for battery, case in cases:
        cname = case.name
        runner_dir = case / "runner"
        cargo = runner_dir / "Cargo.toml"
        with open(cargo, "rb") as f:
            pkg = tomllib.load(f)["package"]["name"]
        rc, so, se, _ = run(["cargo", "build", "--release"], runner_dir, env=runner_env, timeout=900)
        if rc != 0:
            raise SystemExit(f"BUILD FAILED: runner {cname}:\n{se[-3000:]}")
        runner_bin = target_dir / "release" / pkg
        if not runner_bin.exists():
            raise SystemExit(f"BUILD FAILED: runner binary missing for {cname}: {runner_bin}")
        runner_cmd = ["cargo build --release", f"RUSTUP_TOOLCHAIN=1.94.1 CARGO_TARGET_DIR={target_dir}"]

        trees = {}
        builds = {}
        for variant in ("zero", "pattern"):
            tree = work / "cases" / variant / cname
            if tree.exists():
                shutil.rmtree(tree)
            tree.mkdir(parents=True)
            shutil.copytree(case / "test_case", tree / "test_case")
            shutil.copytree(case / "test_vectors", tree / "test_vectors")
            ok, cmd, so, se = cmake_build(tree, variant, tree)
            if not ok:
                raise SystemExit(f"BUILD FAILED: {cname} {variant}:\n{se[-3000:]}")
            trees[variant] = tree
            builds[variant] = " ".join(cmd)

        vectors = sorted((case / "test_vectors").glob("*.json"))
        if not vectors:
            print(f"note: {cname} has no active vectors (0 json); skipped", flush=True)
            continue
        for vp in vectors:
            nvec += 1
            try:
                raw = json.loads(vp.read_text())
            except Exception as ex:
                rec = {"harness_sha": harness_sha, "corpus_commit": COMMIT, "battery": battery,
                       "case": cname, "vector": vp.name, "variant": None, "status": "bad_json",
                       "error": str(ex)}
                fh.write(json.dumps(rec) + "\n")
                continue
            tagged = "has_ub" in raw
            vec_recs = []
            for label, variant in (("A1", "zero"), ("A2", "zero"), ("B1", "pattern"), ("B2", "pattern")):
                rd = work / "runs" / cname / vp.stem / label
                cwd = rd / "cwd"; home = rd / "home"
                if rd.exists():
                    shutil.rmtree(rd)
                cwd.mkdir(parents=True); home.mkdir(parents=True)
                report = rd / "report.json"
                env = {"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "TZ": "UTC", "LANG": "C",
                       "LC_ALL": "C", "HOME": str(home), "LD_PRELOAD": str(shim),
                       "TRACTOR_FILL": variant}
                for k, v in (raw.get("env") or {}).items():
                    env[str(k)] = str(v)
                cmd = [str(runner_bin), "-l", "verbose", "-t", str(trees[variant]),
                       "-o", str(report), "-v", vp.name, "--timeout", "10", "lib"]
                rc, so, se, timed_out = run(cmd, cwd, env, timeout=60)
                verdict = None
                out_stdout, out_stderr = "", ""
                try:
                    rep = json.loads(report.read_text())
                    entry = rep.get(vp.name) or next(iter(rep.values()))
                    verdict = entry.get("result")
                    out_stdout = (entry.get("output") or {}).get("stdout", "")
                    out_stderr = (entry.get("output") or {}).get("stderr", "")
                except Exception:
                    pass
                state = extract_state(norm_console(so))
                if isinstance(verdict, str) and verdict.startswith("Timeout"):
                    timed_out = True
                rec = {
                    "harness_sha": harness_sha, "corpus_commit": COMMIT, "battery": battery,
                    "case": cname, "vector": vp.name, "variant": label, "fill": variant,
                    "tagged": tagged, "status": "ok",
                    "exit": rc, "signal": (-rc if isinstance(rc, int) and rc < 0 else None),
                    "timeout": bool(timed_out), "verdict": verdict,
                    "state": state,
                    "stdout": out_stdout, "stderr": out_stderr,
                    "state_sha256": sha256_bytes((state or "").encode()),
                    "stdout_sha256": sha256_bytes(out_stdout.encode()),
                    "stderr_sha256": sha256_bytes(out_stderr.encode()),
                    "files": snapshot(cwd),
                    "build": {"runner": runner_cmd, "cmake": builds[variant],
                              "clang": clang_v, "rustc": rustc_v, "test_root": str(trees[variant])},
                }
                fh.write(json.dumps(rec) + "\n")
                vec_recs.append(rec)
            bad = [r for r in vec_recs if harness_error(r)]
            if bad:
                raise SystemExit(
                    f"HARNESS ERROR: {cname}/{vp.name}: " +
                    ", ".join(f"{r['variant']} exit={r.get('exit')} verdict={r.get('verdict')}" for r in bad))
    fh.close()
    if not args.dev_out:
        os.replace(tmp, raw_path)
    print(f"wrote {raw_path} ({nvec} vectors, {len(cases)} cases)", flush=True)
    print("harness_sha", harness_sha)


if __name__ == "__main__":
    main()
