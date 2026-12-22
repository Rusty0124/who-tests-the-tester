#!/usr/bin/env python3
"""Summarise cargo-mutants outcomes.json into evidence/<t>/mutants_summary.json.

Usage: mutants_summary.py <target> [run-dir] [out-name]

The run dir is looked up under evidence/<target>/. If it is omitted, the most recently modified
mutants_run* directory is used and echoed to stderr, so a scoped re-run summarises itself instead of
silently reading a stale directory (the A6e trap: a three-mutant re-run printed the score of the old
274-mutant mutants_run directory). An explicit run dir that has no outcomes.json is a hard error.
"""
import json, sys, pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
t = sys.argv[1]
ev = ROOT / "evidence" / t
explicit = len(sys.argv) > 2
run = sys.argv[2] if explicit else None
outname = sys.argv[3] if len(sys.argv) > 3 else "mutants_summary.json"

def newest_run_dir():
    cands = [p for p in ev.glob("mutants_run*") if list(p.rglob("outcomes.json"))]
    if not cands:
        sys.exit(f"no evidence/{t}/mutants_run*/outcomes.json found")
    return max(cands, key=lambda p: max(f.stat().st_mtime for f in p.rglob("outcomes.json")))

base = (ev / run) if run else newest_run_dir()
o_path = next(base.rglob("outcomes.json"), None)
if o_path is None:
    sys.exit(f"no outcomes.json under {base}")
print(f"reading {o_path.relative_to(ROOT)}", file=sys.stderr)
o = json.loads(o_path.read_text())
c = {"CaughtMutant": 0, "MissedMutant": 0, "Unviable": 0, "Timeout": 0}
by_fn = {}; surv = []; timeouts = []
for x in o["outcomes"]:
    s = x["summary"]
    sc = x["scenario"]
    if sc == "Baseline": continue
    m = sc["Mutant"]
    c[s] = c.get(s, 0) + 1
    fn = (m.get("function") or {}).get("function_name", "?")
    d = by_fn.setdefault(fn, {"caught": 0, "missed": 0, "unviable": 0, "timeout": 0})
    d[{"CaughtMutant": "caught", "MissedMutant": "missed", "Unviable": "unviable", "Timeout": "timeout"}[s]] += 1
    loc = f"{m['file']}:{m['span']['start']['line']}:{m['span']['start']['column']}"
    if s == "MissedMutant": surv.append({"loc": loc, "name": m["name"]})
    if s == "Timeout": timeouts.append({"loc": loc, "name": m["name"]})
missed = c["MissedMutant"]
(ev / outname).write_text(json.dumps({
    "source_run_dir": str(base.relative_to(ROOT)),
    "caught": c["CaughtMutant"], "missed": missed, "unviable": c["Unviable"], "timeout": c["Timeout"],
    "score": (c["CaughtMutant"] + c["Timeout"]) / max(1, c["CaughtMutant"] + c["Timeout"] + missed),
    "score_excl_timeouts": c["CaughtMutant"] / max(1, c["CaughtMutant"] + missed),
    "score_definition": "(caught + timeout) / (caught + timeout + missed); unviable excluded",
    "by_function": by_fn, "survivors": surv, "timeouts": timeouts}, indent=1))
print(json.dumps({k: c[k] for k in c}), "score", (c["CaughtMutant"] + c["Timeout"]) / max(1, c["CaughtMutant"] + c["Timeout"] + missed))
