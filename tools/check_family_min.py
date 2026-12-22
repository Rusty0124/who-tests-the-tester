#!/usr/bin/env python3
"""Require each named family to reach a minimum case count in a sbdiff JSONL.

Usage: check_family_min.py RUN.jsonl --families png,jpeg --min 1000000
Exit 0 when every named family has at least MIN cases, 1 otherwise.
"""
import argparse, collections, json, sys

ap = argparse.ArgumentParser()
ap.add_argument("run")
ap.add_argument("--families", default="png,jpeg")
ap.add_argument("--min", type=int, default=1000000)
a = ap.parse_args()
cases = collections.Counter()
with open(a.run) as fh:
    for line in fh:
        line = line.strip()
        if not line:
            continue
        try:
            d = json.loads(line)
        except json.JSONDecodeError:
            continue
        if "family" in d and "cases" in d:
            cases[d["family"]] += int(d.get("cases", 0) or 0)
bad = 0
for fam in [x.strip() for x in a.families.split(",") if x.strip()]:
    n = cases.get(fam, 0)
    ok = n >= a.min
    print("%-10s cases=%d min=%d %s" % (fam, n, a.min, "OK" if ok else "FAIL"))
    if not ok:
        bad += 1
print("family minimum: %s" % ("PASS" if bad == 0 else "FAIL"))
sys.exit(1 if bad else 0)
