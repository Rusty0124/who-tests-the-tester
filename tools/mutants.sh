#!/usr/bin/env bash
# Mutation testing of the core crate against the differential harness. Usage: mutants.sh <target> [jobs]
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"; cd "$ROOT"
T="$1"; J="${2:-3}"
OUT="$ROOT/evidence/$T/mutants_run"; rm -rf "$OUT"; mkdir -p "$OUT"
# baseline sanity: the unmutated tree must pass the very test suite used to kill mutants (a failing baseline would
# make every mutant look "caught")
if ! /usr/bin/timeout 3000 /usr/bin/cargo test --profile fastcheck -p "$T-harness" -p "$T-core" -q > "$ROOT/evidence/$T/mutants_baseline.log" 2>&1; then echo "baseline test suite fails on unmutated code; mutation score would be meaningless" >&2; echo "BASELINE FAILED" >> "$ROOT/evidence/$T/mutants_baseline.log"; exit 1; fi
echo "BASELINE PASSED $(date -Is)" >> "$ROOT/evidence/$T/mutants_baseline.log"
/usr/bin/timeout 14400 /usr/bin/cargo mutants -p "$T-core" --test-package "$T-harness" --test-package "$T-core" --profile fastcheck -j "$J" --timeout-multiplier 6 --minimum-test-timeout 90 -o "$OUT" > "$ROOT/evidence/$T/mutants.log" 2>&1
/usr/bin/python3 -I "$ROOT/tools/mutants_summary.py" "$T"
