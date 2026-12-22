#!/usr/bin/env bash
# 60-second live demo: whole corpus through C and the Rust shim (per-format table), 100,000 mutated hostile inputs,
# sanitizer crashes in the C vs clean Rust results. Usage: tools/demo.sh [target]
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"; cd "$ROOT"
T="${1:-stb_image}"
echo "building (cached)..."
cargo build --profile fastcheck -p stb_image-core -p stb_image-shim -p stb_image-harness -q 2>&1 | tail -3
targets/stb_image/build_worker.sh shim target/fastcheck/libstb_image_shim.a build/stb_image/workers >/dev/null 2>&1
mkdir -p evidence/demo
target/fastcheck/sbdiff demo --subject shim --threads 12 --seed "${DEMO_SEED:-2026}" --label demo
rc=$?
echo
echo "upstream test programs against the Rust shim:"
targets/stb_image/upstream_tests.sh c evidence/demo >/dev/null 2>&1
targets/stb_image/upstream_tests.sh shim evidence/demo target/fastcheck/libstb_image_shim.a >/dev/null 2>&1
python3 -I tools/upstream_summary.py evidence/demo | sed 's/^/   /'
exit $rc
