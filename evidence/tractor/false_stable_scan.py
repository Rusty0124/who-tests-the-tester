#!/usr/bin/env python3
"""Size the false-stable population between run 1 and the aborted run 2.

Read-only over the two committed raw files. A vector is a false-stable candidate when run 1
recorded it nondeterministic (its A1/A2 or B1/B2 pair disagreed) and the aborted run 2 recorded
it status ok (its pairs agreed), i.e. run 2's two runs per variant happened to land on the same
outcome. Writes one JSONL row per run-1-nondeterministic vector to stdout.
"""
import collections, json, pathlib

R1 = pathlib.Path(__file__).resolve().parent / "raw_37960ee08a7c644ee66e29855eca33903f702e67.jsonl"
R2 = pathlib.Path(__file__).resolve().parent / "raw2_37960ee08a7c644ee66e29855eca33903f702e67_ABORTED_015_stop.jsonl"


def load(p):
    return {(d["program"], d["vector"]): d for d in map(json.loads, p.open())}


def distinct(rec, keys):
    runs = rec.get("runs") or {}
    if not all(k in runs for k in keys):
        return None
    return len({(runs[k]["rc"], runs[k]["stdout_sha"], runs[k]["stderr_sha"]) for k in keys})


def main():
    r1, r2 = load(R1), load(R2)
    nondet1 = sorted(k for k, d in r1.items() if d.get("nondeterministic") is True)
    counts = collections.Counter()
    for key in nondet1:
        d1, d2 = r1[key], r2.get(key)
        if d2 is None:
            cls = "not_reached_by_run2"
        elif d2.get("status") == "ok":
            cls = "false_stable"
        elif d2.get("status") == "nondeterministic":
            cls = "still_nondeterministic"
        else:
            cls = "other:" + str(d2.get("status"))
        counts[cls] += 1
        row = {"program": key[0], "vector": key[1],
               "run1_status": d1.get("status"), "run2_status": d2.get("status") if d2 else None,
               "run1_distinct_zero": distinct(d1, ("A1", "A2")),
               "run1_distinct_pattern": distinct(d1, ("B1", "B2")),
               "run2_distinct_zero": distinct(d2, ("A1", "A2")) if d2 else None,
               "run2_distinct_pattern": distinct(d2, ("B1", "B2")) if d2 else None,
               "run1_stdout_lens": [d1["runs"][k]["stdout_len"] for k in ("A1", "A2", "B1", "B2")],
               "run2_stdout_lens": [d2["runs"][k]["stdout_len"] for k in ("A1", "A2", "B1", "B2")] if d2 else None,
               "run2_bucket": d2.get("bucket") if d2 else None,
               "classification": cls}
        print(json.dumps(row))
    print(json.dumps({"summary": {"run1_records": len(r1), "run2_records": len(r2),
                                  "run1_nondeterministic": len(nondet1),
                                  "classifications": dict(counts)}}))


if __name__ == "__main__":
    main()
