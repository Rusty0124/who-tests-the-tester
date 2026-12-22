#!/usr/bin/env python3
"""Measure the three A8b JPEG fuzz artifacts across C release_nosimd, Rust core and shim.

/usr/bin/time is not installed on this host. Peak RSS comes from wait4
ru_maxrss (KiB on Linux), the same field GNU time reports. The 6 GB cap is
RLIMIT_AS (address space), matching the fuzzer's 6144 MiB RSS limit as closely
as a per-process rlimit can.
"""
import hashlib, json, pathlib, re, shutil, statistics, subprocess, sys, tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent.parent
TOOL = ROOT / "tools" / "fuzz_measure"
SRC = ROOT / "build" / "stb_image_fuzz_artifacts" / "a8b_fuzz_jpeg" / "1792516801"
DST = ROOT / "evidence" / "stb_image" / "fuzz_a8b_artifacts"
CAP = 6144
TIMEOUT = 300

def sh(cmd, **kw):
    return subprocess.run(cmd, cwd=ROOT, text=True, capture_output=True, **kw)

def check(cmd):
    r = sh(cmd)
    if r.returncode != 0:
        sys.stderr.write(r.stdout + r.stderr)
        raise SystemExit("command failed: " + " ".join(map(str, cmd)))
    return r.stdout

def sha256(p):
    h = hashlib.sha256()
    with open(p, "rb") as f:
        for b in iter(lambda: f.read(1 << 20), b""):
            h.update(b)
    return h.hexdigest()

def run_one(cmd, cap, tag):
    out = pathlib.Path(tempfile.gettempdir()) / ("fm_" + tag + ".out")
    err = pathlib.Path(tempfile.gettempdir()) / ("fm_" + tag + ".err")
    r = sh([sys.executable, str(TOOL / "run_one.py"), "--cap-mb", str(cap),
            "--timeout", str(TIMEOUT), "--stdout", str(out), "--stderr", str(err),
            "--", *cmd])
    if r.returncode != 0:
        sys.stderr.write(r.stdout + r.stderr)
        raise SystemExit("run_one failed for " + tag)
    meta = json.loads(r.stdout)
    text = out.read_text(errors="replace") if out.exists() else ""
    etext = err.read_text(errors="replace") if err.exists() else ""
    return meta, text, etext

def parse_result(meta, text):
    if "load=success" in text:
        return "success"
    m = re.search(r"load=error reason=(.*)", text)
    if m:
        return "error:" + m.group(1).strip()
    if meta.get("signal"):
        return "signal:" + str(meta["signal"])
    if meta.get("exit") not in (0, None):
        return "exit:" + str(meta["exit"])
    return "no-result"

def parse_dims(text):
    m = re.search(r"info=(\d+) dims=(\d+)x(\d+) comp=(\d+)", text)
    return (int(m.group(1)), int(m.group(2)), int(m.group(3)), int(m.group(4))) if m else None

def over(meta, result):
    # A library size guard can return outofmem without allocating; only RSS or a SIGKILL
    # counts as exceeding the cap.
    return meta["maxrss_kib"] / 1024.0 >= CAP or result.startswith("signal:9")

def main():
    DST.mkdir(parents=True, exist_ok=True)
    arts = sorted(p for p in SRC.iterdir() if p.is_file())
    manifest = []
    for p in arts:
        q = DST / p.name
        shutil.copy2(p, q)
        manifest.append({"name": p.name, "bytes": q.stat().st_size, "sha256": sha256(q)})
    (DST / "SHA256SUMS").write_text("".join(m["sha256"] + "  " + m["name"] + "\n" for m in manifest))

    check(["cargo", "build", "--release", "--manifest-path", str(TOOL / "Cargo.toml")])
    rust_bin = TOOL / "target" / "release" / "fuzz-measure"
    cdir = TOOL / "target" / "measure"
    cdir.mkdir(parents=True, exist_ok=True)
    check(["clang", "-O2", "-fwrapv", "-w", "-DWITH_IMPL", "-DSTBI_NO_SIMD",
           "-I", str(ROOT / "targets/stb_image/upstream"),
           str(TOOL / "measure.c"), "-lm", "-o", str(cdir / "c_nosimd")])
    shimlib = ROOT / "target/fastcheck/libstb_image_shim.a"
    check(["clang", "-O2", "-fwrapv", "-w",
           "-I", str(ROOT / "targets/stb_image/upstream"),
           str(TOOL / "measure.c"), str(shimlib), "-lm", "-ldl", "-lpthread",
           "-o", str(cdir / "shim")])
    bins = {"c": cdir / "c_nosimd", "core": rust_bin, "shim": rust_bin}

    results = []
    for art in arts:
        path = str(DST / art.name)
        info = {}
        for impl in ("c", "core", "shim"):
            cmd = [str(bins[impl])] + ([] if impl == "c" else [impl]) + ["info", path]
            meta, text, _ = run_one(cmd, 0, art.name + "_" + impl + "_info")
            info[impl] = parse_dims(text)
        row = {"artifact": art.name, "bytes": (DST / art.name).stat().st_size, "info": info, "impl": {}}
        for impl in ("c", "core", "shim"):
            cmd = [str(bins[impl])] + ([] if impl == "c" else [impl]) + ["load", path]
            meta0, text0, _ = run_one(cmd, 0, art.name + "_" + impl + "_n")
            meta6, text6, _ = run_one(cmd, CAP, art.name + "_" + impl + "_6")
            row["impl"][impl] = {
                "no_cap": {"meta": meta0, "result": parse_result(meta0, text0), "rss_mib": round(meta0["maxrss_kib"] / 1024.0, 1)},
                "cap": {"meta": meta6, "result": parse_result(meta6, text6), "rss_mib": round(meta6["maxrss_kib"] / 1024.0, 1)},
            }
        # slow-unit timing: three no-cap runs, median user time
        if art.name.startswith("slow-unit"):
            row["timing"] = {}
            for impl in ("c", "core", "shim"):
                cmd = [str(bins[impl])] + ([] if impl == "c" else [impl]) + ["load", path]
                vals = []
                for i in range(3):
                    m, t, _ = run_one(cmd, 0, art.name + "_" + impl + "_t" + str(i))
                    vals.append({"user_s": m["user_s"], "wall_s": m["wall_s"], "result": parse_result(m, t)})
                row["timing"][impl] = {
                    "user_s": round(statistics.median(v["user_s"] for v in vals), 3),
                    "wall_s": round(statistics.median(v["wall_s"] for v in vals), 3),
                    "result": [v["result"] for v in vals],
                }
        # verdict
        c = row["impl"]["c"]; core = row["impl"]["core"]; shim = row["impl"]["shim"]
        c_over = over(c["no_cap"]["meta"], c["no_cap"]["result"])
        rust_over = (over(core["no_cap"]["meta"], core["no_cap"]["result"])
                     or over(shim["no_cap"]["meta"], shim["no_cap"]["result"]))
        if c_over and rust_over:
            row["verdict"] = "matches C (C and Rust both exceed); criterion 4 passes on measurement"
        elif c_over and not rust_over:
            row["verdict"] = "Rust stays under C's OOM; no defect"
        elif (not c_over) and rust_over:
            ratio = max(core["no_cap"]["rss_mib"], shim["no_cap"]["rss_mib"]) / max(c["no_cap"]["rss_mib"], 1.0)
            row["verdict"] = "Rust defect: Rust exceeds, C under; max RSS ratio %.2f" % ratio
        elif c["no_cap"]["result"] == "success" and (core["no_cap"]["result"] != "success" or shim["no_cap"]["result"] != "success"):
            row["verdict"] = "Rust defect: C succeeds, Rust does not"
        else:
            row["verdict"] = "matches C"
        results.append(row)
        print(art.name, row["verdict"], file=sys.stderr)

    out = {"method": {"peak_rss": "wait4 ru_maxrss (KiB)", "cap": "RLIMIT_AS 6144 MiB", "timeout_s": TIMEOUT,
                      "note": "/usr/bin/time is not installed on this host; wait4 gives the same ru_maxrss field."},
           "artifacts": manifest, "results": results}
    (ROOT / "evidence/stb_image/fuzz_a8b_measurements.json").write_text(json.dumps(out, indent=1) + "\n")

    lines = []
    lines.append("| artifact | impl | info dims (w x h, comp) | no limit: result / RSS MiB | 6 GB cap: result / RSS MiB |")
    lines.append("|---|---|---|---|---|")
    for r in results:
        for impl in ("c", "core", "shim"):
            inf = r["info"][impl]
            d = ("%dx%d, %d" % (inf[1], inf[2], inf[3])) if inf else "n/a"
            n = r["impl"][impl]["no_cap"]; k = r["impl"][impl]["cap"]
            lines.append("| %s | %s | %s | %s / %.1f | %s / %.1f |" % (
                r["artifact"], impl, d, n["result"], n["rss_mib"], k["result"], k["rss_mib"]))
    lines.append("")
    for r in results:
        lines.append("- " + r["artifact"] + ": " + r["verdict"])
        if "timing" in r:
            t = r["timing"]
            lines.append("  slow-unit timing (median of 3, user seconds): C %.3f, core %.3f, shim %.3f" % (
                t["c"]["user_s"], t["core"]["user_s"], t["shim"]["user_s"]))
    text = "\n".join(lines) + "\n"
    (ROOT / "evidence/stb_image/fuzz_a8b_table.txt").write_text(text)
    print(text, end="")

if __name__ == "__main__":
    main()
