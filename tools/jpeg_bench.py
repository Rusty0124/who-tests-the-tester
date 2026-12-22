#!/usr/bin/env python3
"""JPEG speed: Rust core and shim vs C -O2 NO_SIMD and C -O2 SSE2.

Corpus: targets/stb_image/corpus/**/*.jpg plus build/stb_image/gen_corpus/jpeg/*.jpg.
The default run requires the 400-file generated set. Timing is median of 9 batches,
calibrated to about 40 ms. Files that fail to decode in any implementation are
counted as skipped and excluded from the medians. Real and generated images are
reported separately. Rust is built with the bench profile (lto=fat, codegen-units=1).
"""
import argparse, json, pathlib, statistics, subprocess, sys, tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
TOOL = ROOT / "tools" / "jpeg_bench"

def sh(cmd, **kw):
    return subprocess.run(cmd, cwd=ROOT, text=True, capture_output=True, **kw)

def check(cmd):
    r = sh(cmd)
    if r.returncode != 0:
        sys.stderr.write(r.stdout + r.stderr)
        raise SystemExit("command failed: " + " ".join(map(str, cmd)))
    return r.stdout

def parse_tsv(text, ncols):
    out = {}
    for line in text.splitlines():
        parts = line.rstrip("\n").split("\t")
        if len(parts) != ncols:
            continue
        try:
            vals = [float(x) for x in parts[1:]]
        except ValueError:
            continue
        out[parts[0]] = vals
    return out

def default_files():
    corpus = sorted(str(p.relative_to(ROOT)) for p in (ROOT / "targets/stb_image/corpus").rglob("*.jpg"))
    gen = sorted(str(p.relative_to(ROOT)) for p in (ROOT / "build/stb_image/gen_corpus/jpeg").glob("*.jpg"))
    if len(gen) != 400:
        raise SystemExit("generated JPEG corpus has %d files, expected 400" % len(gen))
    return corpus + gen

def group_of(name):
    return "generated" if name.startswith("build/stb_image/gen_corpus") else "real"

def med(vals):
    return round(statistics.median(vals), 4) if vals else None

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out-dir", default="evidence/stb_image/a8b_speed_r2")
    ap.add_argument("--json", default=None)
    ap.add_argument("--table", default=None)
    ap.add_argument("--files", default=None, help="optional list file; skips the 400 check")
    args = ap.parse_args()

    out = ROOT / args.out_dir
    out.mkdir(parents=True, exist_ok=True)
    jpath = pathlib.Path(args.json) if args.json else out / "jpeg.json"
    tpath = pathlib.Path(args.table) if args.table else out / "jpeg_table.txt"
    if jpath.exists() or tpath.exists():
        raise SystemExit("refusing to overwrite " + str(jpath) + " / " + str(tpath))

    files = ([l.strip() for l in pathlib.Path(args.files).read_text().splitlines() if l.strip()]
             if args.files else default_files())
    if not files:
        raise SystemExit("no JPEG files")

    print("building Rust core/shim benchmark with the bench profile", file=sys.stderr)
    build_out = check(["cargo", "build", "--profile", "bench", "--message-format=json",
                       "--manifest-path", str(TOOL / "Cargo.toml")])
    rust_bin = None
    prof = {}
    for line in build_out.splitlines():
        try:
            msg = json.loads(line)
        except json.JSONDecodeError:
            continue
        if msg.get("reason") == "compiler-artifact" and (msg.get("target") or {}).get("name") == "jpeg-bench" and msg.get("executable"):
            rust_bin = pathlib.Path(msg["executable"])
            prof = msg.get("profile") or {}
    if rust_bin is None:
        raise SystemExit("cargo did not report a jpeg-bench executable")
    ctoml = (TOOL / "Cargo.toml").read_text()
    if 'lto = "fat"' not in ctoml or "codegen-units = 1" not in ctoml:
        raise SystemExit("bench profile is not lto=fat codegen-units=1")
    ptxt = "jpeg bench profile: opt-level=%s lto=fat codegen-units=1 executable=%s" % (prof.get("opt_level", "?"), rust_bin)
    print(ptxt, file=sys.stderr)
    (out / "jpeg_profile.txt").write_text(ptxt + "\n")

    cdir = TOOL / "target" / "c"
    cdir.mkdir(parents=True, exist_ok=True)
    for name, extra in (("nosimd", ["-DSTBI_NO_SIMD"]), ("sse2", [])):
        check(["clang", "-O2", "-fwrapv", "-w", "-DWITH_IMPL", *extra,
               "-I", str(ROOT / "targets/stb_image/upstream"),
               str(TOOL / "jpeg_bench.c"), "-lm", "-o", str(cdir / name)])

    with tempfile.NamedTemporaryFile("w", delete=False) as f:
        listfile = f.name
        f.write("\n".join(files) + "\n")
    try:
        core_shim = parse_tsv(check([str(rust_bin), listfile]), 5)
        c_nosimd = parse_tsv(check([str(cdir / "nosimd"), listfile]), 3)
        c_sse2 = parse_tsv(check([str(cdir / "sse2"), listfile]), 3)
    finally:
        pathlib.Path(listfile).unlink(missing_ok=True)

    rows = []
    skipped = []
    missing = []
    for name in files:
        if name not in core_shim or name not in c_nosimd or name not in c_sse2:
            missing.append(name); continue
        cns, cok, sns, sok = core_shim[name]
        no, nok = c_nosimd[name][0], c_nosimd[name][1]
        se, sek = c_sse2[name][0], c_sse2[name][1]
        if min(cok, sok, nok, sek) != 1:
            skipped.append(name); continue
        rows.append({
            "group": group_of(name),
            "file": name,
            "bytes": (ROOT / name).stat().st_size,
            "c_nosimd_ns": no, "c_sse2_ns": se, "core_ns": cns, "shim_ns": sns,
            "core_vs_nosimd": cns / no if no else None,
            "core_vs_sse2": cns / se if se else None,
            "shim_vs_nosimd": sns / no if no else None,
            "shim_vs_sse2": sns / se if se else None,
        })
    if missing:
        raise SystemExit("missing timing rows for %d files (first: %s)" % (len(missing), missing[0]))
    if not rows:
        raise SystemExit("all JPEG decodes failed; nothing to report")

    def summary(rs):
        return {
            "files": len(rs),
            "median_core_vs_nosimd": med([r["core_vs_nosimd"] for r in rs]),
            "median_core_vs_sse2": med([r["core_vs_sse2"] for r in rs]),
            "median_shim_vs_nosimd": med([r["shim_vs_nosimd"] for r in rs]),
            "median_shim_vs_sse2": med([r["shim_vs_sse2"] for r in rs]),
        }
    groups = {g: summary([r for r in rows if r["group"] == g]) for g in ("real", "generated")}
    overall = summary(rows)

    lines = []
    lines.append("| group | file | bytes | C noSIMD ns | C SSE2 ns | core ns | shim ns | core/no | core/sse | shim/no | shim/sse |")
    lines.append("|---|---|---|---|---|---|---|---|---|---|---|")
    for r in rows:
        lines.append("| %s | %s | %d | %.0f | %.0f | %.0f | %.0f | %.2f | %.2f | %.2f | %.2f |" % (
            r["group"], r["file"], r["bytes"], r["c_nosimd_ns"], r["c_sse2_ns"], r["core_ns"], r["shim_ns"],
            r["core_vs_nosimd"], r["core_vs_sse2"], r["shim_vs_nosimd"], r["shim_vs_sse2"]))
    lines.append("")
    def fr(x):
        return "n/a" if x is None else "%.2f" % x
    for g in ("real", "generated"):
        s = groups[g]
        lines.append("%s: n=%d, core/noSIMD %s, core/SSE2 %s, shim/noSIMD %s, shim/SSE2 %s" % (
            g, s["files"], fr(s["median_core_vs_nosimd"]), fr(s["median_core_vs_sse2"]),
            fr(s["median_shim_vs_nosimd"]), fr(s["median_shim_vs_sse2"])))
    lines.append("overall: n=%d, core/noSIMD %s, core/SSE2 %s, shim/noSIMD %s, shim/SSE2 %s" % (
        overall["files"], fr(overall["median_core_vs_nosimd"]), fr(overall["median_core_vs_sse2"]),
        fr(overall["median_shim_vs_nosimd"]), fr(overall["median_shim_vs_sse2"])))
    lines.append("skipped failed decodes: %d" % len(skipped))
    text = "\n".join(lines) + "\n"
    print(text, end="")
    tpath.parent.mkdir(parents=True, exist_ok=True)
    tpath.write_text(text)
    jpath.parent.mkdir(parents=True, exist_ok=True)
    jpath.write_text(json.dumps({
        "method": "median of 9 batches, ~40 ms calibration; Rust bench profile lto=fat codegen-units=1; C clang -O2 -fwrapv, NO_SIMD vs SSE2; failed decodes skipped",
        "corpus": "targets/stb_image/corpus/**/*.jpg + build/stb_image/gen_corpus/jpeg/*.jpg",
        "summary": {"overall": overall, "groups": groups, "skipped": len(skipped), "skipped_files": skipped},
        "results": rows,
    }, indent=1) + "\n")
    print("wrote " + str(tpath) + " and " + str(jpath), file=sys.stderr)

if __name__ == "__main__":
    main()
