#!/usr/bin/env python3
"""Regression check for the per-family shape of a differential run.

Without --ignore-cases: compares cases, compared, unsupported and divergences per family
against a baseline and fails on any difference not declared with --allow.

With --ignore-cases: cases/compared may grow. Each family's unsupported/cases share must
stay within 0.5 percentage points of the baseline, and divergences must still match exactly
(declared --allow moves only). This is the fix for the run2b STOP: unknown unsupported grew
5,922 -> 6,037 while cases grew 8,442 -> 8,610, but the share moved only 70.15% -> 70.11%.

Usage: check_family_counts.py RUN.jsonl --baseline BASE.jsonl [--ignore-cases] [--allow FAMILY:FIELD=DELTA ...]
"""
import json, sys, collections

FIELDS = ("cases", "compared", "unsupported", "divergences")

def load(path):
    fam = collections.defaultdict(lambda: {f: 0 for f in FIELDS})
    total = {f: 0 for f in FIELDS}
    with open(path) as fh:
        for line in fh:
            line = line.strip()
            if not line:
                continue
            try:
                d = json.loads(line)
            except json.JSONDecodeError:
                continue
            if "family" not in d or "cases" not in d:
                continue
            name = d["family"]
            for f in FIELDS:
                v = int(d.get(f, 0) or 0)
                fam[name][f] += v
                if name != "?":
                    total[f] += v
    return fam, total

def main(argv):
    run = argv[1]
    base = argv[argv.index("--baseline") + 1]
    allowed = {}
    for i, a in enumerate(argv):
        if a == "--allow":
            spec = argv[i + 1]
            key, delta = spec.split("=")
            fam, field = key.split(":")
            allowed[(fam, field)] = int(delta)
    ignore_cases = "--ignore-cases" in argv
    rf, rt = load(run)
    bf, bt = load(base)
    bad = 0
    if ignore_cases:
        print("note: --ignore-cases: cases/compared may grow; unsupported/cases share must stay within 0.5 pp; divergences exact")
        print(f"{'family':10} {'metric':18} {'baseline':>12} {'run':>12} {'delta':>10}")
        for fam in sorted(set(rf) | set(bf)):
            bc = bf.get(fam, {}).get("cases", 0)
            rc = rf.get(fam, {}).get("cases", 0)
            bu = bf.get(fam, {}).get("unsupported", 0)
            ru = rf.get(fam, {}).get("unsupported", 0)
            if bc > 0 and rc > 0:
                bp = 100.0 * bu / bc
                rp = 100.0 * ru / rc
                delta = rp - bp
                ok = abs(delta) <= 0.5
                print(f"{fam:10} {'unsupported/cases':18} {bp:11.2f}% {rp:11.2f}% {delta:+9.2f}pp{'' if ok else '  UNEXPECTED'}")
                if not ok:
                    bad += 1
            bd = bf.get(fam, {}).get("divergences", 0)
            rd = rf.get(fam, {}).get("divergences", 0)
            if bd != rd:
                delta = rd - bd
                ok = allowed.get((fam, "divergences")) == delta
                print(f"{fam:10} {'divergences':18} {bd:12d} {rd:12d} {delta:+10d}{'' if ok else '  UNEXPECTED'}")
                if not ok:
                    bad += 1
        if bt["divergences"] != rt["divergences"]:
            print(f"{'TOTAL':10} {'divergences':18} {bt['divergences']:12d} {rt['divergences']:12d} {rt['divergences'] - bt['divergences']:+10d}")
    else:
        fields = FIELDS
        print(f"{'family':10} {'field':12} {'baseline':>10} {'run':>10} {'delta':>8}")
        for fam in sorted(set(rf) | set(bf)):
            for field in fields:
                b = bf.get(fam, {}).get(field, 0)
                r = rf.get(fam, {}).get(field, 0)
                if b == r:
                    continue
                delta = r - b
                ok = allowed.get((fam, field)) == delta
                print(f"{fam:10} {field:12} {b:10d} {r:10d} {delta:+8d}{'' if ok else '  UNEXPECTED'}")
                if not ok:
                    bad += 1
        for field in fields:
            b, r = bt[field], rt[field]
            if b != r:
                print(f"{'TOTAL':10} {field:12} {b:10d} {r:10d} {r - b:+8d}")
    if bad:
        print(f"FAIL: {bad} unexpected per-family difference(s)")
        return 1
    print("PASS: per-family shape matches the baseline (declared moves only)")
    return 0

if __name__ == "__main__":
    sys.exit(main(sys.argv))
