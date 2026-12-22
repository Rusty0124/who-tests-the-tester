#!/usr/bin/env bash
# C baseline: oracle builds, upstream test programs on the original C, ref_results.csv pass count.
set -u
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"; cd "$ROOT"
mkdir -p evidence/stb_image
targets/stb_image/build_oracles.sh > evidence/stb_image/oracle_build.log 2>&1
targets/stb_image/upstream_tests.sh c evidence/stb_image
