#!/usr/bin/env bash
# stb_image evidence runs (called by tools/verify.sh). Usage: verify_target.sh [--quick|full]
set -u
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"; cd "$ROOT"
MODE="${1:-full}"; EVD=evidence/stb_image
if [ "$MODE" = "--quick" ]; then GEN=100000; SHIMGEN=50000; else GEN=${GEN:-1200000}; SHIMGEN=${SHIMGEN:-400000}; fi
TH=${THREADS:-12}
fail=0; step(){ echo "== $*"; }
run(){ if "$@"; then echo "   ok"; else echo "   FAILED: $*"; fail=1; fi; }
SHIMLIB=target/fastcheck/libstb_image_shim.a
step "build (fastcheck profile: opt-level 2, overflow checks ON, debuginfo)"; run cargo build --profile fastcheck -p stb_image-core -p stb_image-shim -p stb_image-harness -q
run targets/stb_image/build_worker.sh shim "$SHIMLIB" build/stb_image/workers
step "unit tests (core + harness)"; run timeout 1800 cargo test --profile fastcheck -p stb_image-core -p stb_image-harness -q
SEED=$(date +%s)
D=target/fastcheck/sbdiff
step "differential: Rust core vs sanitized C (corpus, truncation sweep, zlib, generated+mutated)"
run timeout 3000 $D corpus --subject core --threads "$TH" --pattern-every 1 --seed "$SEED" --label core --json $EVD/diff_run.jsonl --quiet
run timeout 10800 $D trunc  --subject core --threads "$TH" --seed "$SEED" --label core --json $EVD/diff_run.jsonl --quiet
run timeout 3000 $D zlib   --subject core --threads "$TH" --cases $((GEN/2)) --seed "$SEED" --label core --json $EVD/diff_run.jsonl --quiet
run timeout 3000 $D gen    --subject core --threads "$TH" --cases "$GEN" --seed "$SEED" --label core --json $EVD/diff_run.jsonl --quiet
step "differential: internal helpers, Ctx primitives, convert_format, HDR/LDR, boundary dims, zlib alignment, all-family headers"
for C in helpers ctx convert hdr dims zlib2 headers; do
  run timeout 3000 $D $C --subject core --threads 4 --cases "$GEN" --seed "$SEED" --label core --json $EVD/diff_run.jsonl --quiet
done
step "differential: Rust SHIM (C ABI, incl. FILE*) vs sanitized C"
run timeout 3000 $D corpus --subject shim --threads "$TH" --pattern-every 0 --seed "$SEED" --label shim --json $EVD/diff_run.jsonl --quiet
run timeout 10800 $D trunc  --subject shim --threads "$TH" --pattern-every 0 --seed "$SEED" --label shim --json $EVD/diff_run.jsonl --quiet
run timeout 3000 $D zlib   --subject shim --threads "$TH" --pattern-every 0 --cases $((SHIMGEN/2)) --seed "$SEED" --label shim --json $EVD/diff_run.jsonl --quiet
run timeout 3000 $D gen    --subject shim --threads "$TH" --pattern-every 0 --cases "$SHIMGEN" --seed "$SEED" --label shim --json $EVD/diff_run.jsonl --quiet
step "upstream tests: original C, then Rust shim"
run targets/stb_image/upstream_tests.sh c $EVD
run targets/stb_image/upstream_tests.sh shim $EVD "$SHIMLIB"
step "ABI inventory"; run targets/stb_image/abi_check.sh "$SHIMLIB"
step "interop (harness-independent)"; run targets/stb_image/interop/interop.sh "$SHIMLIB" $EVD
step "threaded differential"; run targets/stb_image/interop/threaded.sh "$SHIMLIB" $EVD
exit $fail
