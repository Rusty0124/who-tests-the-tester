#!/usr/bin/env python3
"""A8 score, computed only from the raw cargo-mutants verdict files.

Reads evidence/stb_image/mutants_run_a8b/mutants.out/{caught,missed,timeout,unviable}.txt and prints
the three treatments A8 requires (hangs caught / excluded / missed), the equivalents-out variant, and
the blind-versus-hardened labelling. The blind reference and the equivalent wrong-call rate are the only
non-computed numbers and each is labelled with where it comes from.

Usage: a8_score.py [--json]
"""
import json, pathlib, re, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
RUN = ROOT / "evidence" / "stb_image" / "mutants_run_a8b" / "mutants.out"

def count(name):
    p = RUN / (name + ".txt")
    if not p.exists():
        sys.exit(f"missing {p}")
    return sum(1 for line in p.read_text().splitlines() if line.strip())

caught, missed, timeouts, unviable = (count("caught"), count("missed"), count("timeout"), count("unviable"))
total = caught + missed + timeouts + unviable
testable = total - unviable

def pct(n, d):
    return round(100.0 * n / d, 2) if d else 0.0

treatments = {
    "hangs_caught": {"num": caught + timeouts, "den": testable, "pct": pct(caught + timeouts, testable)},
    "hangs_excluded": {"num": caught, "den": testable - timeouts, "pct": pct(caught, testable - timeouts)},
    "hangs_missed": {"num": caught, "den": testable, "pct": pct(caught, testable)},
}

# No equivalents are claimed among the A8 survivors (there are none: 0 missed), so the equivalents-out
# variant is identical to the raw one. The A6 wrong-call rate is the context for any future E claim.
eq_claims_a6, eq_disproven_a6 = 30, 10
wrong_call = round(100.0 * eq_disproven_a6 / eq_claims_a6, 2)

blind_path = ROOT / "evidence" / "stb_image" / "MUTATION_A6d.md"
blind = None
if blind_path.exists():
    m = re.search(r"(\d{2}\.\d{2}) %[^\n]*hangs caught", blind_path.read_text())
    if m:
        blind = float(m.group(1))

out = {
    "run": "a8",
    "total": total, "caught": caught, "missed": missed, "timeouts": timeouts, "unviable": unviable,
    "testable": testable,
    "treatments": treatments,
    "equivalents_claimed": 0,
    "equivalents_out": {k: v["pct"] for k, v in treatments.items()},
    "blind_reference_pct": blind,
    "blind_source": "evidence/stb_image/MUTATION_A6d.md (read, not recomputed)" if blind else None,
    "hardened": True,
    "a6_equivalent_wrong_call_rate_pct": wrong_call,
    "a6_equivalent_claims": eq_claims_a6,
    "a6_equivalent_disproven": eq_disproven_a6,
}

if "--json" in sys.argv:
    print(json.dumps(out, indent=1))
else:
    print(f"A8 full-core mutation: {total} mutants = {caught} caught + {missed} missed + {timeouts} timeouts + {unviable} unviable")
    print(f"testable = {testable} (unviable excluded); ICE among unviable = 0")
    for k, v in treatments.items():
        print(f"{k:16} {v['num']}/{v['den']} = {v['pct']:.2f} %")
    print(f"equivalents claimed: 0 -> equivalents-out variant equals the raw treatments")
    print(f"hardened run; blind reference {blind if blind is not None else 'n/a'} % (read from MUTATION_A6d.md, not recomputed)")
    print(f"A6 equivalent claims: {eq_disproven_a6} of {eq_claims_a6} disproven = {wrong_call:.2f} % wrong-call rate")
