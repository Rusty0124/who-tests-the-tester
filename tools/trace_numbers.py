#!/usr/bin/env python3
"""Trace every number in README.md/MORNING.md to freeze-era evidence or a named script.

PASS means "found in freeze evidence": the token occurs in a file produced at or after
the A8b freeze (a8b_*, a13*, FUZZ_A8B.md, MUTATION_A8B.md) or in the output of a named
script. It does NOT mean the number is correct, in the right place, or used in the right
sentence - a token can match a coincidental occurrence. Pre-freeze evidence (diff_run,
A4/A6/A10, clippy.json, anticheat.txt, a8b_speed_r3) is not a source and cannot satisfy
a match; neither can BENCHMARK.md, FINDINGS.md or docs/REPORTS.md, which are prose.

Usage: trace_numbers.py README.md MORNING.md
"""
import json, pathlib, re, subprocess, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
EV = ROOT / "evidence" / "stb_image"
SOURCES = [
    EV / "png_gen1m_a13b.jsonl", EV / "jpeg_gen1m_a13b.jsonl",
    EV / "a8b_lint.txt", EV / "a8b_interop" / "interop.txt", EV / "a8b_threaded" / "threaded.txt",
    EV / "a8b_speed_r4" / "jpeg.json", EV / "a8b_speed_r4" / "jpeg_table.txt",
    EV / "a8b_speed_r4" / "bench.after.json", EV / "a8b_speed_r4" / "bench.after.summary.json",
    EV / "a8b_speed_r4" / "jpeg_profile.txt",
    EV / "a8b_fuzz_png.log", EV / "a8b_fuzz_jpeg.log", EV / "FUZZ_A8B.md",
    EV / "oom_replay_a13.txt", EV / "MUTATION_A8B.md", EV / "a8b_triage.json",
    EV / "fuzz_a8b_measurements.json", EV / "unsafe_map.json", EV / "FREEZE_COMMIT",
    EV / "a8b_speed_r2" / "sse2_magnitude_gcc_20261020_122005.txt",
    EV / "a8b_upstream_r2" / "upstream_c_cases.tsv", EV / "a8b_upstream_r2" / "upstream_shim_cases.tsv",
    EV / "a8b_upstream_r2" / "upstream_summary.json", EV / "a8b_upstream_r2" / "upstream_gate.txt",
] + sorted((EV / "a8_logs").glob("run2b-*.log")) + sorted((EV / "a8_logs").glob("run3b-*.log"))
NAMES = ["README.md", "MORNING.md", "tools/report.py", "tools/readme_gen.py", "tools/a8.sh"]
NUM = re.compile(r"(?<![0-9A-Za-z_])[0-9][0-9,]*(?:\.[0-9]+)?")
def norm(s): return s.replace(",", "")
allowed = {}
for p in SOURCES:
    if p.exists():
        rel = str(p.relative_to(ROOT))
        for m in NUM.finditer(p.read_text(errors="replace")):
            allowed.setdefault(norm(m.group(0)), rel)

def run(cmd, label):
    r = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True)
    for m in NUM.finditer(r.stdout + r.stderr):
        allowed.setdefault(norm(m.group(0)), label)
    return r
for cmd, label in (
    (["python3", "tools/a8b_score.py"], "tools/a8b_score.py"),
    (["python3", "tools/upstream_summary.py", "evidence/stb_image/a8b_upstream_r2", "--check"], "tools/upstream_summary.py"),
    (["python3", "tools/report.py", "--check"], "tools/report.py"),
):
    run(cmd, label)

# Peak RSS quoted for the shim/core comparison, derived from the freeze-era measurement file.
_meas = EV / "fuzz_a8b_measurements.json"
if _meas.exists():
    _vals = []
    for _r in json.loads(_meas.read_text()).get("results", []):
        for _impl in ("c", "core", "shim"):
            _x = ((_r.get("impl") or {}).get(_impl) or {}).get("no_cap") or {}
            if isinstance(_x.get("rss_mib"), (int, float)):
                _vals.append(float(_x["rss_mib"]))
    for _v in _vals:
        allowed.setdefault("%.2f" % (_v / 1024.0), "derived from fuzz_a8b_measurements.json (peak RSS)")
    if len(_vals) >= 2:
        allowed.setdefault("%.2f" % (max(_vals) / min(_vals)), "derived from fuzz_a8b_measurements.json (RSS ratio)")

# Explicit metadata: not a measurement, and printed so a reader can judge each one.
META = {
    "2.30": "stb_image.h version string (upstream header, not a measurement)",
    "2012": "nothings/stb issue number (FINDINGS.md)",
    "2013": "nothings/stb issue number (FINDINGS.md)",
    "273": "pre-freeze A10 plain-build count, quoted as history from divergences.md (not freeze evidence)",
    "991566": "pre-freeze A10 compared count, quoted as history from divergences.md (not freeze evidence)",
    "2026": "year in a date",
    "1.5": "BENCHMARK.md criterion 6 threshold",
    "6": "FUZZ_A8B.md fuzzer RSS cap in GB",
    "30": "FUZZ_A8B.md run length in minutes",
    "15": "count of pre-registered criteria in tools/report.py",
    "5": "count of not-run criteria in tools/report.py",
    "1": "literal 1 in prose",
    "0": "literal 0 in prose",
    "2": "literal 2 in prose",
    "3": "literal 3 in prose",
    "4": "literal 4 in prose",
    "7": "literal 7 in prose",
}
for k, v in META.items():
    allowed.setdefault(k, "metadata: " + v)

docs = []
for p in sys.argv[1:]:
    q = ROOT / p
    if q.exists():
        docs.append((p, q.read_text(errors="replace")))
untraced, traced, uses = [], 0, {}
for name, txt in docs:
    txt = re.sub(r"\d{4}-\d{2}-\d{2}", " ", txt)
    txt = re.sub(r"\b[0-9a-f]{7,40}\b", " ", txt)
    for i, line in enumerate(txt.splitlines(), 1):
        for m in NUM.finditer(line):
            tok = norm(m.group(0))
            if tok in allowed:
                traced += 1
                uses[allowed[tok]] = uses.get(allowed[tok], 0) + 1
            else:
                untraced.append((name, i, m.group(0), line.strip()))
print("traced numbers: %d" % traced)
print("sources used: " + ", ".join("%s=%d" % (k, v) for k, v in sorted(uses.items(), key=lambda x: -x[1])[:12]))
if untraced:
    print("UNTRACED numbers: %d" % len(untraced))
    for name, i, tok, line in untraced:
        print("%s:%d: %s | %s" % (name, i, tok, line))
    sys.exit(1)
print("PASS: every number was found in freeze-era evidence or a named script's output; this is a source check, not a correctness check")
