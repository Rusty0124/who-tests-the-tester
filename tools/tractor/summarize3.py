#!/usr/bin/env python3
"""Summarise run 3 raw3 JSONL into summary3.json / summary3.md (T5 counts)."""
import json, pathlib, sys, collections

ROOT = pathlib.Path(__file__).resolve().parent.parent.parent
EV = ROOT / "evidence" / "tractor"
COMMIT = "37960ee08a7c644ee66e29855eca33903f702e67"
BUCKETS = ("flagged_and_tagged", "flagged_not_tagged", "tagged_not_flagged", "neither")
OBS = ("state", "stdout", "exit", "signal", "timeout", "files")
STD = ("state", "stdout", "stderr", "exit", "signal", "timeout", "files")


def obs(r):
    return {k: r.get(k) for k in OBS}


def differs(a, b, keys):
    return any(a.get(k) != b.get(k) for k in keys)


def harness_error(r):
    """A record with no verdict, or a runner failure exit, is a harness error."""
    if r.get("verdict") is None:
        return True
    e = r.get("exit")
    return isinstance(e, int) and (e < 0 or e in (4, 5, 101))


def main():
    raw = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else EV / f"raw3_{COMMIT}.jsonl"
    out_json = pathlib.Path(sys.argv[2]) if len(sys.argv) > 2 else EV / "summary3.json"
    recs = [json.loads(l) for l in raw.read_text().splitlines() if l.strip()]
    harness = next((r.get("harness_sha") for r in recs if r.get("harness_sha")), None)
    by = collections.defaultdict(dict)
    bad = []
    for r in recs:
        if r.get("status") == "bad_json":
            bad.append({"case": r.get("case"), "vector": r.get("vector")})
            continue
        by[(r["case"], r["vector"])][r["variant"]] = r

    counts = collections.Counter()
    aux = collections.Counter()
    nondet, stderr_only, he, per_case = [], [], [], collections.Counter()
    match_a = match_b = 0
    for (case, vec), v in sorted(by.items()):
        if not all(k in v for k in ("A1", "A2", "B1", "B2")):
            aux["incomplete"] += 1
            continue
        a1, a2, b1, b2 = v["A1"], v["A2"], v["B1"], v["B2"]
        if any(harness_error(x) for x in (a1, a2, b1, b2)):
            aux["harness_error"] += 1
            he.append(f"{case}/{vec}")
            bucket = "harness_error"
        elif differs(a1, a2, STD) or differs(b1, b2, STD):
            aux["nondeterministic"] += 1
            nondet.append(f"{case}/{vec}")
            bucket = "nondeterministic"
        else:
            flag = differs(a1, b1, OBS)
            so = (a1.get("stderr") != b1.get("stderr"))
            if so and not flag:
                aux["stderr_only"] += 1
                stderr_only.append(f"{case}/{vec}")
            tagged = bool(a1.get("tagged"))
            if flag and tagged:
                bucket = "flagged_and_tagged"
            elif flag:
                bucket = "flagged_not_tagged"
            elif tagged:
                bucket = "tagged_not_flagged"
            else:
                bucket = "neither"
        if bucket != "harness_error":
            counts[bucket] += 1
        per_case[case] += 1
        if a1.get("verdict") == "Pass":
            match_a += 1
        if b1.get("verdict") == "Pass":
            match_b += 1

    summary = {
        "harness_sha": harness,
        "corpus_commit": COMMIT,
        "cases": len({c for c, _ in by}),
        "vectors": len(by),
        "records": len(recs),
        "counts": {b: counts.get(b, 0) for b in BUCKETS},
        "auxiliary": {"nondeterministic": aux.get("nondeterministic", 0),
                      "stderr_only": aux.get("stderr_only", 0),
                      "harness_error": aux.get("harness_error", 0),
                      "build_failed": 0, "bad_json": len(bad),
                      "incomplete": aux.get("incomplete", 0)},
        "match_a": match_a, "match_b": match_b,
        "nondeterministic_vectors": nondet,
        "stderr_only_vectors": stderr_only,
        "harness_error_vectors": he,
        "bad_json_vectors": bad,
        "per_case": {k: per_case[k] for k in sorted(per_case)},
    }
    out_json.write_text(json.dumps(summary, indent=2) + "\n")
    md = ["# TRACTOR run 3 summary (library cases)", "",
          f"Harness sha: {harness}", f"Corpus commit: {COMMIT}",
          f"Cases: {summary['cases']}  Vectors: {summary['vectors']}  Records: {summary['records']}", "",
          "## Counts", ""]
    md += [f"- {b}: {summary['counts'][b]}" for b in BUCKETS]
    md += ["", "## Auxiliary", ""]
    md += [f"- {k}: {v}" for k, v in summary["auxiliary"].items()]
    md += ["", f"match_a: {match_a}  match_b: {match_b}", ""]
    if nondet:
        md += ["## Nondeterministic", ""] + [f"- {x}" for x in nondet] + [""]
    if stderr_only:
        md += ["## stderr_only", ""] + [f"- {x}" for x in stderr_only] + [""]
    if he:
        md += ["## harness_error", ""] + [f"- {x}" for x in he] + [""]
    (out_json.with_suffix(".md")).write_text("\n".join(md) + "\n")
    print(json.dumps({k: summary[k] for k in ("counts", "auxiliary", "match_a", "match_b")}, indent=2))


if __name__ == "__main__":
    main()
