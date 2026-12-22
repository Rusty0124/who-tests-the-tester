#!/usr/bin/env python3
"""Re-run B01_synthetic/009_stack_buffer_overflow test09_overflow_int2 20 times per variant and
invocation mode, recording rc and stdout/stderr hashes. Writes JSONL to stdout."""
import hashlib, json, os, pathlib, shutil, subprocess, tempfile

CORPUS = pathlib.Path("/tmp/tractor-corpus/Public-Tests/B01_synthetic/009_stack_buffer_overflow")
SHIM = pathlib.Path("/tmp/diag009/libtractorheap.so")
A = pathlib.Path("/tmp/diag009/a/B01_synthetic_009_stack_buffer_overflow_a")
B = pathlib.Path("/tmp/diag009/b/B01_synthetic_009_stack_buffer_overflow_b")
VECTOR = json.loads((CORPUS / "test_vectors/test09_overflow_int2.json").read_text())


def sha(b):
    return hashlib.sha256(b).hexdigest()


def run(binary, mode, fill):
    tmp = pathlib.Path(tempfile.mkdtemp(prefix="t9-"))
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
           "stdout_len": len(p.stdout), "stderr_len": len(p.stderr)}
    shutil.rmtree(tmp, ignore_errors=True)
    return out


def main():
    if not (SHIM.exists() and A.exists() and B.exists()):
        raise SystemExit("build the shim and the two 009 binaries first")
    for variant, fill, binary in (("zero", "zero", A), ("pattern", "pattern", B)):
        for mode in ("a", "b"):
            for i in range(1, 21):
                row = {"vector": "B01_synthetic/009_stack_buffer_overflow/test_vectors/test09_overflow_int2.json",
                       "variant": variant, "mode": mode, "run": i, **run(binary, mode, fill)}
                print(json.dumps(row))


if __name__ == "__main__":
    main()
