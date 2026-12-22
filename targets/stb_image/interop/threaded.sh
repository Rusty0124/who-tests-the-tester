#!/usr/bin/env bash
# make threaded: N threads with different thread-local settings, C vs Rust shim, digests must be identical.
# Usage: threaded.sh <libshim.a> <evidence-dir> [threads] [iterations]
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"; ROOT="$(cd "$HERE/../../.." && pwd)"
SHIMLIB="$(readlink -f "$1")"; mkdir -p "$2"; EVD="$(cd "$2" && pwd)"; NT="${3:-12}"; IT="${4:-60}"
U="$ROOT/targets/stb_image/upstream"; W="$ROOT/build/stb_image/threaded"; rm -rf "$W"; mkdir -p "$W/pub"
n=$(grep -n '^#ifdef STB_IMAGE_IMPLEMENTATION' "$U/stb_image.h" | head -1 | cut -d: -f1); head -n $((n-1)) "$U/stb_image.h" > "$W/pub/stb_image.h"
clang -O1 -g -w -pthread -DWITH_IMPL -I"$U" "$HERE/threaded.c" -lm -o "$W/t_c" || exit 1
clang -O1 -g -w -pthread -I"$W/pub" "$HERE/threaded.c" "$SHIMLIB" -lm -ldl -o "$W/t_rs" || exit 1
FILES=$(find "$U/tests/pngsuite/primary" "$U/tests/pngsuite/iphone" "$U/tests/pngsuite/16bit" "$U/tests/pngsuite/corrupt" -name '*.png' | sort | awk 'NR%3==0' | head -60)
LOG="$EVD/threaded.txt"; : > "$LOG"
"$W/t_c" "$NT" "$IT" "$W/out_c" $FILES 2>> "$LOG"; rc_c=$?
"$W/t_rs" "$NT" "$IT" "$W/out_rs" $FILES 2>> "$LOG"; rc_rs=$?
# per-thread digests identical?
if diff <(grep -v '^reason_leaks' "$W/out_c") <(grep -v '^reason_leaks' "$W/out_rs") >/dev/null; then dig=IDENTICAL; else dig=DIFFERENT; fi
{
  echo "files=$(echo $FILES | wc -w) threads=$NT iterations=$IT"
  echo "C:    exit=$rc_c  $(grep reason_leaks "$W/out_c")"
  echo "Rust: exit=$rc_rs $(grep reason_leaks "$W/out_rs")"
  echo "per-thread digests C vs Rust: $dig"
  echo "RESULT: $([ "$dig" = IDENTICAL ] && [ $rc_rs = 0 ] && echo PASS || echo FAIL)"
} | tee -a "$LOG"
[ "$dig" = IDENTICAL ] && [ $rc_rs = 0 ]
