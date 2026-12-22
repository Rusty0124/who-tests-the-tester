#!/usr/bin/env bash
# A/B: run the 14 diff_smoke commands in a tree and emit one JSON line each with counts and seconds.
# Usage: ab_diff_smoke.sh <tree> <out.jsonl>
set -u
T="$1"; OUT="$2"; : > "$OUT"
cd "$T" || exit 1
D="$T/target/fastcheck/sbdiff"
[ -x "$D" ] || { echo "no sbdiff at $D" >&2; exit 1; }
run() { local cmd="$1"; shift; "$D" "$cmd" --subject core --seed 12345 --threads 4 --pattern-every 0 --label ab --json "$OUT" --quiet "$@" >/dev/null 2>&1; }
run corpus --cases 30000
SB_TRUNC_JPEG_STEP=40 run trunc --cases 30000
run zlib --cases 30000
run gen --cases 30000
run helpers --cases 30000
run ctx --cases 30000
run convert --cases 30000
run hdr --cases 30000
run dims --cases 30000
run zlib2 --cases 30000
run headers --cases 30000
run header_fixed --cases 30000
run jpegprefix --cases 30000
run genjpeg --cases 4500
echo AB_DONE
