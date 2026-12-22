#!/usr/bin/env python3
"""Recompute the run-2 counts from the committed raw2 JSONL alone.

Buckets are derived here from status/flag/tagged; the stored bucket field is ignored, so this is an
independent check of the harness's own counting. Primary counts are the four pre-registered buckets;
nondeterministic and stderr_only are reported separately as auxiliary counts.

Usage:
  recompute2.py               # run 2 only (reads raw2_<corpus commit>.jsonl)
  recompute2.py --with-run1   # also derives the old side from raw_<corpus commit>.jsonl
"""
import argparse, collections, json, pathlib

COMMIT = "37960ee08a7c644ee66e29855eca33903f702e67"
OUT = pathlib.Path(__file__).resolve().parent.parent.parent / "evidence" / "tractor"
PRIMARY = ("flagged_and_tagged", "flagged_not_tagged", "tagged_not_flagged", "neither")


def bucket(rec):
    """Derive the bucket from status/flag/tagged only; never read rec['bucket']."""
    status = rec.get("status")
    if status != "ok":
        return status
    if rec.get("flag"):
        return "flagged_and_tagged" if rec.get("tagged") else "flagged_not_tagged"
    return "tagged_not_flagged" if rec.get("tagged") else "neither"


def summarise(path):
    recs = [json.loads(line) for line in path.open() if line.strip()]
    derived = collections.Counter(bucket(r) for r in recs)
    return {
        "raw": path.name,
        "records": len(recs),
        "cases": len({r["program"] for r in recs}),
        "primary": {k: derived.get(k, 0) for k in PRIMARY},
        "nondeterministic": derived.get("nondeterministic", 0),
        "stderr_only": sum(1 for r in recs if r.get("stderr_only")),
        "other_statuses": {k: v for k, v in sorted(derived.items()) if k not in PRIMARY + ("nondeterministic",)},
        "totals": {"cases": len({r["program"] for r in recs}), "vectors": len(recs)},
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--with-run1", action="store_true")
    args = ap.parse_args()
    new = summarise(OUT / ("raw2_" + COMMIT + ".jsonl"))
    if args.with_run1:
        old = summarise(OUT / ("raw_" + COMMIT + ".jsonl"))
        print(json.dumps({"old": old, "new": new}, indent=1))
    else:
        print(json.dumps(new, indent=1))


if __name__ == "__main__":
    main()
