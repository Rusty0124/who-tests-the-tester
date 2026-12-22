#!/usr/bin/env python3
"""Compare our translation (core + shim) with the c2rust transpilation of the same C: evidence/<t>/c2rust_summary.json"""
import json, re, subprocess, sys, pathlib
ROOT = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import unsafe_map
t = sys.argv[1]
T = ROOT / "targets" / t
ev = ROOT / "evidence" / t

def code_lines(path):
    n = 0
    p = pathlib.Path(path)
    for f in (p.rglob("*.rs") if p.is_dir() else [p]):
        for l in f.read_text().splitlines():
            s = l.strip()
            if s and not s.startswith("//") and not s.startswith("#!["): n += 1
    return n

def unsafe_stats(d):
    items = unsafe_map.scan(d)
    rng = set()
    for i in items:
        rng.update((i["file"], l) for l in range(i["line"], i["line"] + i["lines"]))
    return {"unsafe_fns": sum(1 for i in items if i["kind"] == "fn"), "unsafe_blocks": sum(1 for i in items if i["kind"] == "block"), "unsafe_lines": len(rng)}

def raw_ptrs(d):
    n = 0
    for p in pathlib.Path(d).rglob("*.rs"):
        for l in p.read_text().splitlines():
            n += len(re.findall(r"\*(?:mut|const) ", l.split("//")[0]))
    return n

def count_fns(d):
    return sum(len(re.findall(r"\bfn \w+", p.read_text())) for p in pathlib.Path(d).rglob("*.rs"))

def clippy(manifest, nightly=False):
    cmd = ["cargo"] + (["+nightly"] if nightly else []) + ["clippy", "--message-format=json", "--manifest-path", manifest]
    r = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, env={**__import__("os").environ, "RUSTUP_AUTO_INSTALL": "0"})
    return sum(1 for l in r.stdout.splitlines() if '"level":"warning"' in l and '"code":{"code":"' in l)

core = T / "core" / "src"; shim = T / "shim" / "src"; c2r = T / "c2rust_base" / "src"
cs, ss, xs = unsafe_stats(core), unsafe_stats(shim), unsafe_stats(c2r)
runs = [json.loads(l) for l in (ev / "diff_run.jsonl").read_text().splitlines() if l.strip()]
def rate(subject):
    c = d = 0
    for r in runs:
        if r.get("subject") == subject and r.get("family") == "png":
            c += r["compared"]; d += r["divergences"]
    return (c - d, c)
c2 = rate("C2rust"); co = rate("Core")
bench = json.loads((ev / "bench_summary.json").read_text()) if (ev / "bench_summary.json").exists() else None
rows = {
 "functions": [f"{count_fns(core)} core + {count_fns(shim)} shim", count_fns(c2r)],
 "unsafe fns": [f"{cs['unsafe_fns']} core + {ss['unsafe_fns']} shim (C-ABI exports)", xs["unsafe_fns"]],
 "unsafe blocks": [f"{cs['unsafe_blocks']} core + {ss['unsafe_blocks']} shim", xs["unsafe_blocks"]],
 "unsafe lines (union of unsafe fn/block spans)": [f"{cs['unsafe_lines']} core + {ss['unsafe_lines']} shim", xs["unsafe_lines"]],
 "raw-pointer uses (*mut / *const tokens)": [f"{raw_ptrs(core)} core + {raw_ptrs(shim)} shim", raw_ptrs(c2r)],
 "clippy warnings (default lints)": [f"{clippy(str(T/'core'/'Cargo.toml'))} core, {clippy(str(T/'shim'/'Cargo.toml'))} shim", f"{clippy(str(T/'c2rust_base'/'Cargo.toml'), True)} (crate-level allows disabled none; transpiler output)"],
 "lines of Rust (non-blank, non-comment)": [f"{code_lines(core)} core + {code_lines(shim)} shim", code_lines(c2r)],
 "differential PNG requests identical to C": [f"{co[0]}/{co[1]}", f"{c2[0]}/{c2[1]}" if c2[1] else "not run"],
 "translation scope": ["PNG + zlib decoder, all format tests/info, JPEG header (loaders for other formats pending)", "whole library, -DSTBI_NO_SIMD (c2rust cannot translate the SSE2 intrinsics)"],
}
speed = []
if bench:
    if bench.get("core_geomean"): speed.append(("core (safe, no SIMD)", bench["core_geomean"]))
    if bench.get("ext_shim_geomean"): speed.append(("shim (core + malloc copy)", bench["ext_shim_geomean"]))
    if bench.get("ext_c2rust_geomean"): speed.append(("c2rust baseline", bench["ext_c2rust_geomean"]))
    rows["speed vs C -O2 (geomean time ratio, 1.00 = same)"] = [", ".join(f"{n} {v:.2f}x" for n, v in speed if n.startswith(("core", "shim"))), f"{bench['ext_c2rust_geomean']:.2f}x" if bench.get("ext_c2rust_geomean") else "not run"]
(ev / "c2rust_summary.json").write_text(json.dumps({"rows": rows, "speed": speed, "core": cs, "shim": ss, "c2rust": xs}, indent=1))
print(json.dumps(rows, indent=1))
