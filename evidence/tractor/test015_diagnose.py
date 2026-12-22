#!/usr/bin/env python3
"""Re-run B01_synthetic/015_return_stack_buffer bad.json 20 times per variant and invocation
mode, recording rc and stdout/stderr hashes. Writes JSONL to stdout.

mode a = run-1 invocation: argv[0] is a long absolute path to a binary named like run 1
         (evidence/tractor/.bins/B01_synthetic_015_return_stack_buffer_a).
mode b = T1 invocation: binary copied to a fresh cwd as ./driver, argv[0] == "./driver".
"""
import base64, hashlib, json, os, pathlib, shutil, subprocess, tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent.parent
CORPUS = pathlib.Path("/tmp/tractor-corpus/Public-Tests/B01_synthetic/015_return_stack_buffer")
WORK = pathlib.Path("/tmp/diag015")
SHIM = WORK / "libtractorheap.so"
VECTOR = json.loads((CORPUS / "test_vectors/bad.json").read_text())
VECTOR_REL = "B01_synthetic/015_return_stack_buffer/test_vectors/bad.json"


def sha(b):
    return hashlib.sha256(b).hexdigest()


def build_shim():
    WORK.mkdir(parents=True, exist_ok=True)
    p = subprocess.run(["clang", "-shared", "-fPIC", "-O2", "-o", str(SHIM),
                        str(ROOT / "tools" / "tractor" / "heap_shim.c"), "-ldl"],
                       capture_output=True, text=True)
    if p.returncode != 0:
        raise SystemExit("shim build failed: " + p.stderr)
    return SHIM


def build(variant, outbin):
    src = CORPUS / "test_case" / "src"
    outbin.parent.mkdir(parents=True, exist_ok=True)
    cmd = ["clang", "-O1", "-g", "-fno-omit-frame-pointer",
           "-ftrivial-auto-var-init=" + variant, "-I", str(src),
           *map(str, sorted(src.rglob("*.c"))), "-o", str(outbin), "-lm"]
    p = subprocess.run(cmd, capture_output=True, text=True)
    if p.returncode != 0:
        raise SystemExit("build failed " + variant + ": " + p.stderr)
    return outbin


def run(binary, mode, fill):
    tmp = pathlib.Path(tempfile.mkdtemp(prefix="t15-"))
    cwd, home = tmp / "cwd", tmp / "home"
    cwd.mkdir(); home.mkdir()
    if mode == "b":
        dst = cwd / "driver"
        shutil.copy2(binary, dst)
        os.chmod(dst, 0o755)
        argv = ["./driver"]
    else:
        argv = [str(binary)]
    env = {"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "TZ": "UTC", "LANG": "C",
           "LC_ALL": "C", "HOME": str(home), "LD_PRELOAD": str(SHIM), "TRACTOR_FILL": fill}
    p = subprocess.run(argv, input=(VECTOR.get("stdin") or "").encode(), cwd=cwd, env=env,
                       timeout=10, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    out = {"rc": p.returncode, "stdout_sha256": sha(p.stdout), "stderr_sha256": sha(p.stderr),
           "stdout_len": len(p.stdout), "stderr_len": len(p.stderr),
           "stdout_repr": p.stdout.decode("utf-8", "replace")[:64],
           "argv0": argv[0], "binary": str(binary)}
    shutil.rmtree(tmp, ignore_errors=True)
    return out


def main():
    build_shim()
    bins = {}
    for variant in ("zero", "pattern"):
        bins[("a", variant)] = build(variant, WORK / "a" /
                                     ("B01_synthetic_015_return_stack_buffer_"
                                      + ("a" if variant == "zero" else "b")))
        bins[("b", variant)] = build(variant, WORK / "b" / "B01_synthetic" /
                                     "015_return_stack_buffer" / variant / "driver")
    for variant, fill in (("zero", "zero"), ("pattern", "pattern")):
        for mode in ("a", "b"):
            for i in range(1, 21):
                row = {"vector": VECTOR_REL, "variant": variant, "mode": mode, "run": i,
                       **run(bins[(mode, variant)], mode, fill)}
                print(json.dumps(row))


if __name__ == "__main__":
    main()
