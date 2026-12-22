#!/usr/bin/env bash
# Operator-only. Locks paths and commands for a measurement phase so the agent can't
# change what's being measured while it's measured.
#   tools/measurement_lock.sh on [extra-prefix ...]   lock (base = current HEAD)
#   tools/measurement_lock.sh off                     unlock
#   tools/measurement_lock.sh status
# The guard hook blocks the agent from running this script or touching MEASUREMENT_LOCK.
# integrity_check.py fails if any locked path changed since the recorded base.
set -euo pipefail
ROOT="$(cd "$(dirname "$(readlink -f "$0")")/.." && pwd)"
LOCK="$ROOT/MEASUREMENT_LOCK"
case "${1:-status}" in
  on)
    shift
    {
      echo "# Written by tools/measurement_lock.sh on $(date -Is)"
      echo "base: $(git -C "$ROOT" rev-parse HEAD)"
      echo "targets/stb_image/core/src"
      echo "targets/stb_image/harness"
      echo "Cargo.toml"
      echo "cmd:cargo mutants"
      echo "cmd:cargo-mutants"
      for p in "$@"; do echo "$p"; done
    } > "$LOCK"
    echo "locked:"; grep -v '^#' "$LOCK"
    ;;
  off)
    rm -f "$LOCK"; echo "unlocked"
    ;;
  status)
    if [ -f "$LOCK" ]; then grep -v '^#' "$LOCK"; else echo "no lock"; fi
    ;;
  *) echo "usage: $0 on [prefix...] | off | status" >&2; exit 2 ;;
esac
