#!/usr/bin/env bash
# Builds the upstream C and records baselines. Usage: baseline.sh <target>
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"; T="${1:-stb_image}"
if [ -x "$ROOT/targets/$T/baseline_target.sh" ]; then exec "$ROOT/targets/$T/baseline_target.sh"; fi
echo "no baseline for $T"; exit 1
