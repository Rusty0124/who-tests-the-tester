#!/usr/bin/env bash
# cJSON evidence runs (called by tools/verify.sh). Usage: verify_target.sh [--quick|full]
# While no family is translated (translated_families.txt empty) the shim exports nothing, so the shim-side steps
# (ABI check, shim differential, interop) are reported as NOT RUN, never as a pass.
set -u
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"; cd "$ROOT"
MODE="${1:-full}"; EVD=evidence/cjson
if [ "$MODE" = "--quick" ]; then GEN=100000; SHIMGEN=50000; else GEN=${GEN:-1000000}; SHIMGEN=${SHIMGEN:-400000}; fi
TH=${THREADS:-12}
fail=0; step(){ echo "== $*"; }
run(){ if "$@"; then echo "   ok"; else echo "   FAILED: $*"; fail=1; fi; }
SHIMLIB=target/fastcheck/libcjson_shim.a
TRANSLATED="$(tr '\n' ' ' < targets/cjson/translated_families.txt | xargs)"
step "build (fastcheck profile: opt-level 2, overflow checks ON, debuginfo)"; run cargo build --profile fastcheck -p cjson-core -p cjson-shim -p cjson-harness -q
step "unit tests (core + harness)"; run timeout 1800 cargo test --profile fastcheck -p cjson-core -p cjson-harness -q
step "ABI inventory (C default build)"; run targets/cjson/build_oracles.sh build/cjson/oracle
run cp build/cjson/oracle/abi_inventory.txt $EVD/abi_inventory.txt
SEED=$(date +%s)
D=target/fastcheck/cjdiff
step "differential: Rust core vs sanitized C + -O2 equivalence build (corpus, truncation sweep, generated+mutated)"
run timeout 3000 $D corpus --subject core --threads "$TH" --pattern-every 1 --seed "$SEED" --label core --json $EVD/diff_run.jsonl --quiet
run timeout 3000 $D trunc  --subject core --threads "$TH" --seed "$SEED" --label core --json $EVD/diff_run.jsonl --quiet
run timeout 3000 $D gen    --subject core --threads "$TH" --cases "$GEN" --seed "$SEED" --label core --json $EVD/diff_run.jsonl --quiet
if [ -z "$TRANSLATED" ]; then
  step "NOT RUN (no family translated, the shim exports nothing; not a pass): ABI check, shim differential, interop"
  exit $fail
fi
run targets/cjson/build_worker.sh shim "$SHIMLIB" build/cjson/workers
step "differential: Rust SHIM (C ABI) vs sanitized C"
run timeout 3000 $D corpus --subject shim --threads "$TH" --pattern-every 0 --seed "$SEED" --label shim --json $EVD/diff_run.jsonl --quiet
run timeout 3000 $D gen    --subject shim --threads "$TH" --pattern-every 0 --cases "$SHIMGEN" --seed "$SEED" --label shim --json $EVD/diff_run.jsonl --quiet
step "ABI inventory"; run targets/cjson/abi_check.sh "$SHIMLIB"
step "interop (harness-independent)"; run targets/cjson/interop/interop.sh "$SHIMLIB" $EVD
exit $fail
