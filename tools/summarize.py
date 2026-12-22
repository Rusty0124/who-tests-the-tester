#!/usr/bin/env python3
"""Turns raw logs into small JSON summaries under evidence/<t>/ (baseline, clippy, unsafe map)."""
import json, re, subprocess, sys, pathlib
ROOT = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import unsafe_map

def baseline():
    t = (ROOT / "evidence/heatshrink/baseline_c_tests.log").read_text()
    tot = re.findall(r"^Total: (\d+) tests.*\nPass: (\d+), fail: (\d+), skip: (\d+)", t, re.M)
    (ROOT / "evidence/heatshrink/baseline_summary.json").write_text(json.dumps({
        "static": {"tests": int(tot[0][0]), "pass": int(tot[0][1]), "fail": int(tot[0][2])},
        "dynamic": {"tests": int(tot[1][0]), "pass": int(tot[1][1]), "fail": int(tot[1][2])},
        "text": f"Original C, upstream `make test`: static-alloc build {tot[0][1]}/{tot[0][0]} pass, dynamic-alloc build {tot[1][1]}/{tot[1][0]} pass (raw log evidence/heatshrink/baseline_c_tests.log)."}))
    c = (ROOT / "evidence/cjson/baseline_c_tests.log").read_text()
    m = re.search(r"(\d+)% tests passed(?:, (\d+) tests failed)? out of (\d+)", c)
    unity = re.findall(r"(\d+) Tests (\d+) Failures (\d+) Ignored", c)
    n = sum(int(a) for a, _, _ in unity); f = sum(int(b) for _, b, _ in unity); ig = sum(int(c_) for _, _, c_ in unity)
    tot = int(m.group(3)); failed = int(m.group(2) or 0)
    (ROOT / "evidence/cjson/baseline_summary.json").write_text(json.dumps({
        "programs": tot, "programs_failed": failed, "unity_tests": n, "unity_failures": f, "unity_ignored": ig,
        "text": f"Original C, upstream ctest: {tot - failed}/{tot} test programs pass ({n} Unity test cases, {f} failures, {ig} ignored)."}))

def clippy(t):
    pkg = f"{t}-core"
    if not (ROOT / f"targets/{t}/core/Cargo.toml").exists(): return
    r = subprocess.run(["cargo", "clippy", "-p", pkg, "--all-targets", "--message-format=json", "--", "-D", "warnings"], cwd=ROOT, capture_output=True, text=True)
    w = sum(1 for l in r.stdout.splitlines() if '"level":"warning"' in l or '"level":"error"' in l)
    (ROOT / f"evidence/{t}/clippy.json").write_text(json.dumps({"warnings": w, "exit": r.returncode}))

def unsafe(t):
    d = ROOT / f"targets/{t}/shim/src"
    if not d.exists(): return
    items = unsafe_map.scan(d)
    (ROOT / f"evidence/{t}/unsafe_map.json").write_text(json.dumps({
        "items": items, "blocks": len(items), "lines": sum(i["lines"] for i in items),
        "missing_safety": sum(1 for i in items if i["safety"] is None and i["kind"] in ("block", "impl"))}, indent=1))

if __name__ == "__main__":
    for a in sys.argv[1:]:
        if a == "baseline": baseline()
        elif a.startswith("clippy:"): clippy(a[7:])
        elif a.startswith("unsafe:"): unsafe(a[7:])
