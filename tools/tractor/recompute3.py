#!/usr/bin/env python3
"""Recompute run 3 buckets from raw3 JSONL alone (independent of summarize3)."""
import json, pathlib, sys, collections

ROOT = pathlib.Path(__file__).resolve().parent.parent.parent
EV = ROOT / "evidence" / "tractor"
COMMIT = "37960ee08a7c644ee66e29855eca33903f702e67"


def harness_error(r):
    if r.get("verdict") is None:
        return True
    e = r.get("exit")
    return isinstance(e, int) and (e < 0 or e in (4, 5, 101))


def same_state(a, b):
    return a.get("state") == b.get("state")


def same_stdout(a, b):
    return a.get("stdout") == b.get("stdout")


def same_err(a, b):
    return a.get("stderr") == b.get("stderr")


def same_status(a, b):
    return (a.get("exit") == b.get("exit") and a.get("signal") == b.get("signal")
            and bool(a.get("timeout")) == bool(b.get("timeout")))


def same_files(a, b):
    return a.get("files") == b.get("files")


def main():
    raw = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else EV / f"raw3_{COMMIT}.jsonl"
    summary_path = pathlib.Path(sys.argv[2]) if len(sys.argv) > 2 else EV / "summary3.json"
    recs = [json.loads(l) for l in raw.read_text().splitlines() if l.strip()]
    by = collections.defaultdict(dict)
    for r in recs:
        if r.get("status") == "ok":
            by[(r["case"], r["vector"])][r["variant"]] = r
    counts = collections.Counter()
    nondet = []
    stderr_only = []
    he = []
    for (case, vec), v in sorted(by.items()):
        if set(v) != {"A1", "A2", "B1", "B2"}:
            counts["incomplete"] += 1
            continue
        a1, a2, b1, b2 = v["A1"], v["A2"], v["B1"], v["B2"]
        if any(harness_error(x) for x in (a1, a2, b1, b2)):
            counts["harness_error"] += 1
            he.append(f"{case}/{vec}")
            continue
        det = (same_state(a1, a2) and same_stdout(a1, a2) and same_err(a1, a2)
               and same_status(a1, a2) and same_files(a1, a2)
               and same_state(b1, b2) and same_stdout(b1, b2) and same_err(b1, b2)
               and same_status(b1, b2) and same_files(b1, b2))
        if not det:
            counts["nondeterministic"] += 1
            nondet.append(f"{case}/{vec}")
            continue
        flag = not (same_state(a1, b1) and same_stdout(a1, b1) and same_status(a1, b1)
                    and same_files(a1, b1))
        errdiff = not same_err(a1, b1)
        if errdiff and not flag:
            counts["stderr_only"] += 1
            stderr_only.append(f"{case}/{vec}")
        tagged = bool(a1.get("tagged"))
        if flag and tagged:
            counts["flagged_and_tagged"] += 1
        elif flag:
            counts["flagged_not_tagged"] += 1
        elif tagged:
            counts["tagged_not_flagged"] += 1
        else:
            counts["neither"] += 1
    out = {"counts": {k: counts.get(k, 0) for k in
                      ("flagged_and_tagged", "flagged_not_tagged", "tagged_not_flagged", "neither")},
           "auxiliary": {"nondeterministic": counts.get("nondeterministic", 0),
                         "stderr_only": counts.get("stderr_only", 0),
                         "harness_error": counts.get("harness_error", 0),
                         "incomplete": counts.get("incomplete", 0)},
           "nondeterministic_vectors": nondet, "stderr_only_vectors": stderr_only,
           "harness_error_vectors": he}
    print(json.dumps(out, indent=2))
    if summary_path.exists():
        s = json.loads(summary_path.read_text())
        ok = (s.get("counts") == out["counts"]
              and s.get("auxiliary", {}).get("nondeterministic") == out["auxiliary"]["nondeterministic"]
              and s.get("auxiliary", {}).get("stderr_only") == out["auxiliary"]["stderr_only"])
        print("summary3 match:", "yes" if ok else "NO")
        if not ok:
            print("summary counts:", s.get("counts"), s.get("auxiliary"))
            raise SystemExit(1)


if __name__ == "__main__":
    main()
