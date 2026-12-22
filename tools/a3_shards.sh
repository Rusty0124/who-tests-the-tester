#!/usr/bin/env bash
# A3.2: run the A3 mutation shards back to back, with A3.1 baseline checks between them.
# Usage: tools/a3_shards.sh N M T      (N shards, M = min test timeout in s, T = measured suite time in s)
# Set DRY=1 to print the commands instead of running them.
set -u
N="${1:?N}"; M="${2:?M}"; T="${3:?T}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"; cd "$ROOT"
EV=evidence/stb_image; ST="$EV/a3_shards_status.log"; mkdir -p "$EV"
LIMIT=$(( T * 3 / 2 ))
say() { echo "$(date -Is) $*" | tee -a "$ST"; }
run() { if [ "${DRY:-0}" = 1 ]; then echo "DRY: $*"; return 0; fi; "$@"; }
avail_gb() { awk '/MemAvailable/ {printf "%d", $2/1048576}' /proc/meminfo; }

if [ "$N" -gt 6 ]; then say "N=$N > 6: A3 forbids starting. Stop."; exit 2; fi
if [ -n "$(git status --porcelain --untracked-files=no)" ]; then say "tracked files are modified; commit or restore first"; exit 2; fi
if pgrep -af 'cargo-mutants|cargo mutants|fuzz_png|fuzz_jpeg|worker_' >/dev/null; then say "stray heavy process running"; pgrep -af 'cargo-mutants|cargo mutants|fuzz_png|fuzz_jpeg|worker_'; exit 2; fi
if [ "$(df --output=avail -BG ~ | tail -1 | tr -dc 0-9)" -lt 20 ]; then say "less than 20 GB free disk"; exit 2; fi

SHARDING=""
if cargo mutants --help 2>&1 | grep -q -- '--sharding'; then SHARDING="--sharding round-robin"; fi
say "start N=$N M=$M T=$T limit=${LIMIT}s sharding='${SHARDING:-none}'"

baseline() {  # $1 = label; returns 0 only if the suite passes within 1.5 x T
  local s e rc d
  s=$(date +%s)
  run cargo test --profile fastcheck -p stb_image-harness -p stb_image-core -q > "$EV/a3_baseline_$1.log" 2>&1; rc=$?
  e=$(date +%s); d=$(( e - s ))
  if [ "${DRY:-0}" = 1 ]; then rc=0; d=0; fi
  if [ $rc -eq 0 ] && [ $d -le $LIMIT ]; then say "baseline $1 OK rc=$rc ${d}s (limit ${LIMIT}s)"; return 0; fi
  say "baseline $1 FAILED rc=$rc ${d}s (limit ${LIMIT}s)"; return 1
}

prev_ok=0
for k in $(seq 0 $((N - 1))); do
  if [ "$N" -eq 1 ]; then OUT="$EV/mutants_run_png_a3"; else OUT="$EV/mutants_run_png_a3_s${k}of${N}"; fi
  VDIR=$(grep "shard $k/$N VALID dir=" "$ST" 2>/dev/null | tail -1 | sed 's/.*dir=//')
  if [ -n "$VDIR" ] && [ -f "$VDIR/mutants.out/outcomes.json" ]; then say "shard $k/$N already VALID ($VDIR), skipping"; prev_ok=1; continue; fi
  if [ "$prev_ok" -ne 1 ]; then baseline "before_s$k" || { say "stop: environment check failed before shard $k/$N"; exit 3; }; fi
  if [ "${DRY:-0}" != 1 ] && [ "$(avail_gb)" -lt 32 ]; then say "stop: only $(avail_gb) GB RAM available (< 32)"; exit 3; fi
  [ -e "$OUT" ] && OUT="${OUT}_retry$(date +%s)"
  SHARDARG=""; [ "$N" -gt 1 ] && SHARDARG="--shard $k/$N $SHARDING"
  say "shard $k/$N start -> $OUT"
  run timeout 28800 cargo mutants -p stb_image-core --test-package stb_image-harness --test-package stb_image-core \
    --profile fastcheck -j 4 --timeout-multiplier 6 --minimum-test-timeout "$M" $SHARDARG \
    --file targets/stb_image/core/src/png.rs --file targets/stb_image/core/src/zlib.rs --file targets/stb_image/core/src/ctx.rs \
    --file targets/stb_image/core/src/lib.rs --file targets/stb_image/core/src/convert.rs \
    -o "$OUT" > "$OUT.console.log" 2>&1
  rc=$?
  say "shard $k/$N cargo-mutants exit $rc (0/2/3 are normal outcomes; 1, 4, 124 are not) dir=$OUT"
  case $rc in 0|2|3) ;; *) say "shard $k/$N INVALID (exit $rc)"; exit 4;; esac
  if baseline "after_s$k"; then say "shard $k/$N VALID dir=$OUT"; prev_ok=1; else say "shard $k/$N INVALID (baseline after failed)"; exit 5; fi
done
say "all $N shards VALID"
