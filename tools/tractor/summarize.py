#!/usr/bin/env python3
"""Read the TRACTOR raw JSONL and emit summary.json + summary.md. No hand-typed numbers."""
import argparse, collections, hashlib, json, pathlib, re, sys


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--raw", required=True)
    ap.add_argument("--out", required=True)
    args = ap.parse_args()
    raw = pathlib.Path(args.raw)
    out = pathlib.Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    recs = [json.loads(l) for l in raw.read_text().splitlines() if l.strip()]
    commit = ""
    m = re.search(r"raw_([0-9a-f]{40})\.jsonl$", raw.name)
    if m:
        commit = m.group(1)

    primary = collections.Counter()
    nondet = build_failed = stderr_only = 0
    one_build_untagged = 0
    flagged_not_tagged = []
    build_failed_cases = set()
    ok = 0
    for r in recs:
        status = r.get("status")
        if status == "build_failed":
            build_failed += 1
            build_failed_cases.add(r.get("program"))
            continue
        if status == "nondeterministic":
            nondet += 1
            continue
        if status != "ok":
            continue
        ok += 1
        tagged = bool(r.get("tagged"))
        flag = bool(r.get("flag"))
        key = ("flagged" if flag else "not_flagged") + "_" + ("tagged" if tagged else "not_tagged")
        primary[key] += 1
        if r.get("stderr_only"):
            stderr_only += 1
        if (not tagged) and r.get("match_a") != r.get("match_b"):
            one_build_untagged += 1
        if flag and not tagged:
            fd = r.get("first_diff")
            if fd:
                detail = "stdout byte %d: a=%s b=%s" % (fd["offset"], fd["a_hex"], fd["b_hex"])
            else:
                detail = "no stdout difference; exit code or output files differ"
            flagged_not_tagged.append({"program": r["program"], "vector": r["vector"], "detail": detail})

    controls = {}
    cp = out / "controls.json"
    if cp.exists():
        controls = json.loads(cp.read_text())
    counts = {
        "corpus_commit": commit,
        "records": len(recs),
        "ok": ok,
        "primary": {
            "flagged_and_tagged": primary["flagged_tagged"],
            "flagged_not_tagged": primary["flagged_not_tagged"],
            "tagged_not_flagged": primary["not_flagged_tagged"],
            "neither": primary["not_flagged_not_tagged"],
        },
        "nondeterministic": nondet,
        "build_failed_vectors": build_failed,
        "build_failed_cases": len(build_failed_cases),
        "stderr_only": stderr_only,
        "untagged_expected_one_build": one_build_untagged,
        "controls": controls,
    }
    (out / "summary.json").write_text(json.dumps({**counts, "flagged_not_tagged": flagged_not_tagged}, indent=2) + "\n")
    lines = ["# TRACTOR public-corpus uninitialised-memory check", "",
             "Corpus commit: " + (commit or "unknown"), "",
             "## Counts", "",
             "- flagged and tagged: %d" % counts["primary"]["flagged_and_tagged"],
             "- flagged and not tagged: %d" % counts["primary"]["flagged_not_tagged"],
             "- tagged and not flagged: %d" % counts["primary"]["tagged_not_flagged"],
             "- neither: %d" % counts["primary"]["neither"],
             "- nondeterministic (A1!=A2 or B1!=B2): %d" % counts["nondeterministic"],
             "- build failed (vectors): %d in %d cases" % (counts["build_failed_vectors"], counts["build_failed_cases"]),
             "- stderr-only differences: %d" % counts["stderr_only"],
             "- un-tagged vectors whose expected output matches only one build: %d" % counts["untagged_expected_one_build"],
             "", "## Flagged and not tagged", ""]
    if flagged_not_tagged:
        for x in flagged_not_tagged:
            lines.append("- %s / %s: %s" % (x["program"], pathlib.Path(x["vector"]).name, x["detail"]))
    else:
        lines.append("- none")
    lines += ["", "Controls: " + json.dumps(controls.get("controls", [])), ""]
    (out / "summary.md").write_text("\n".join(lines) + "\n")
    print(json.dumps({k: v for k, v in counts.items() if k != "controls"}, indent=1))
    return 0


if __name__ == "__main__":
    sys.exit(main())
