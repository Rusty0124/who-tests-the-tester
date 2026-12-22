#!/usr/bin/env python3
"""A8b score, computed from the raw cargo-mutants verdict files plus the triage counts.

Reads evidence/stb_image/mutants_run_a8b/mutants.out/{caught,missed,timeout,unviable}.txt
and evidence/stb_image/a8b_triage.json. compute() is the one place the counts and scores come
from; report.py calls it directly, so the page never reads them back from a hand-written file.

Usage: a8b_score.py [--json]
"""
import json, pathlib, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
RUN = ROOT / "evidence" / "stb_image" / "mutants_run_a8b" / "mutants.out"
TRIAGE = ROOT / "evidence" / "stb_image" / "a8b_triage.json"


def count(name):
    p = RUN / (name + ".txt")
    if not p.exists():
        raise FileNotFoundError(str(p))
    return sum(1 for line in p.read_text().splitlines() if line.strip())


def pct(n, d):
    return round(100.0 * n / d, 2) if d else 0.0


def compute():
    caught, missed, timeouts, unviable = (count("caught"), count("missed"), count("timeout"), count("unviable"))
    total = caught + missed + timeouts + unviable
    testable = total - unviable

    treatments = {
        "hangs_caught": {"num": caught + timeouts, "den": testable, "pct": pct(caught + timeouts, testable)},
        "hangs_excluded": {"num": caught, "den": testable - timeouts, "pct": pct(caught, testable - timeouts)},
        "hangs_missed": {"num": caught, "den": testable, "pct": pct(caught, testable)},
    }

    triage = json.loads(TRIAGE.read_text())
    equiv_claims = triage["equivalent"]
    equiv_out = {
        "hangs_caught": {"num": caught + timeouts, "den": testable - equiv_claims, "pct": pct(caught + timeouts, testable - equiv_claims)},
        "hangs_excluded": {"num": caught, "den": testable - timeouts - equiv_claims, "pct": pct(caught, testable - timeouts - equiv_claims)},
        "hangs_missed": {"num": caught, "den": testable - equiv_claims, "pct": pct(caught, testable - equiv_claims)},
    }

    # The only measured wrong-call rate is A6f's: 10 of 30 equivalent calls were disproven by
    # tests written afterwards. The 27 A8b equivalence claims (6 confirmed + 21 unconfirmed)
    # have not been tested under the lock, so the equivalents-out line carries that error bar.
    prior_calls, prior_disproven = 30, 10
    wrong_call = {
        "prior_calls": prior_calls,
        "prior_disproven": prior_disproven,
        "pct": round(100.0 * prior_disproven / prior_calls, 2),
        "a8b_equivalence_claims": equiv_claims,
        "a8b_claims_tested": 0,
    }

    return {
        "registered_total": total,
        "caught": caught,
        "missed": missed,
        "hangs": timeouts,
        "unviable": unviable,
        "testable": testable,
        "scores": {k: v["pct"] for k, v in treatments.items()},
        "treatments": treatments,
        "equivalents_out": equiv_out,
        "equivalents_out_denominator": testable - equiv_claims,
        "untestable_at_scale": triage["untestable_at_scale"],
        "e_plus_c_scale_adjusted_not_equivalence": {
            "note": "C mutants do change behavior; this is a scale adjustment, not equivalence. U is never subtracted.",
            "hangs_caught": {"num": caught + timeouts, "den": testable - equiv_claims - triage["untestable_at_scale"], "pct": pct(caught + timeouts, testable - equiv_claims - triage["untestable_at_scale"])},
            "hangs_excluded": {"num": caught, "den": testable - timeouts - equiv_claims - triage["untestable_at_scale"], "pct": pct(caught, testable - timeouts - equiv_claims - triage["untestable_at_scale"])},
            "hangs_missed": {"num": caught, "den": testable - equiv_claims - triage["untestable_at_scale"], "pct": pct(caught, testable - equiv_claims - triage["untestable_at_scale"])},
        },
        "wrong_call_rate": wrong_call,
        "triage": triage,
    }


if __name__ == "__main__":
    print(json.dumps(compute(), indent=1))
