#!/usr/bin/env bash
# Builds the C oracle worker variants into build/cjson/workers/.
#   worker_asan_zero    : ASan+UBSan, stack zero-init (the primary oracle: crash survival and diagnosis)
#   worker_asan_pattern : ASan+UBSan, stack pattern-init (detects C reads of uninitialised memory)
#   worker_release      : clang -O2 -g, the pre-registered equivalence build (the reference result)
# Usage: build_worker.sh [outdir]   (shim variant: build_worker.sh shim <libshim.a> <outdir>)
set -eu
HERE="$(cd "$(dirname "$0")" && pwd)"; ROOT="$(cd "$HERE/../.." && pwd)"
U="$HERE/upstream"
if [ "${1:-}" = shim ]; then
  LIB="$2"; OUT="$3"; mkdir -p "$OUT"
  # cJSON.h holds declarations only, so the upstream header is used directly
  clang -O1 -g -w -I"$U" -DUSE_SHIM "$HERE/oracle/worker.c" -I"$HERE/oracle" "$LIB" -lm -ldl -lpthread -o "$OUT/worker_shim"
  exit 0
fi
OUT="${1:-$ROOT/build/cjson/workers}"; mkdir -p "$OUT"
CF="-I$U -w -fno-strict-aliasing"
SAN="-fsanitize=address,undefined -fno-sanitize-recover=undefined -fno-omit-frame-pointer -O1 -g"
clang $CF $SAN -ftrivial-auto-var-init=zero "$HERE/oracle/worker.c" -I"$HERE/oracle" -lm -o "$OUT/worker_asan_zero" &
clang $CF $SAN -ftrivial-auto-var-init=pattern "$HERE/oracle/worker.c" -I"$HERE/oracle" -lm -o "$OUT/worker_asan_pattern" &
clang $CF -O2 -g "$HERE/oracle/worker.c" -I"$HERE/oracle" -lm -o "$OUT/worker_release" &
wait
ls "$OUT"
