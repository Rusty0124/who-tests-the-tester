#!/usr/bin/env bash
# Builds the C oracle worker variants into build/stb_image/workers/.
#   worker_asan_zero    : ASan+UBSan, stack zero-init (the primary oracle)
#   worker_asan_pattern : ASan+UBSan, stack pattern-init (detects C reads of uninitialised memory)
#   worker_nosimd_asan  : like asan_zero but -DSTBI_NO_SIMD (scalar JPEG paths)
#   worker_nosimd_pattern: like asan_pattern but -DSTBI_NO_SIMD
#   worker_release      : plain -O2 (the default C build; used for the SIMD analysis and speed)
#   worker_release_nosimd: -O2 -fwrapv -DSTBI_NO_SIMD, calloc heap AND -ftrivial-auto-var-init=zero stack
#                          (the stated equivalence target; the stack flag was added 2026-10-17 under A10 because
#                          the C reads uninitialised stack in the PNG palette path - finding F-5)
# Usage: build_worker.sh [outdir]   (shim variant: build_worker.sh shim <libshim.a> <outdir>)
set -eu
HERE="$(cd "$(dirname "$0")" && pwd)"; ROOT="$(cd "$HERE/../.." && pwd)"
if [ "${1:-}" = shim ]; then
  LIB="$2"; OUT="$3"; mkdir -p "$OUT"; U="$HERE/upstream"; W="$ROOT/build/stb_image/upstream_shim_pub"; mkdir -p "$W"
  n=$(grep -n '^#ifdef STB_IMAGE_IMPLEMENTATION' "$U/stb_image.h" | head -1 | cut -d: -f1); head -n $((n-1)) "$U/stb_image.h" > "$W/stb_image.h"
  clang -O1 -g -w -I"$W" -DUSE_SHIM "$HERE/oracle/worker.c" -I"$HERE/oracle" "$LIB" -lm -ldl -lpthread -o "$OUT/worker_shim"
  exit 0
fi
OUT="${1:-$ROOT/build/stb_image/workers}"; mkdir -p "$OUT"
U="$HERE/upstream"; CF="-I$U -w -fno-strict-aliasing"
# nonnull-attribute is excluded: it only flags memcpy(NULL, x, 0) for a zero-length IDAT (benign UB, see FINDINGS.md F-1)
SAN="-fsanitize=address,undefined -fno-sanitize=nonnull-attribute -fno-sanitize-recover=undefined -fno-omit-frame-pointer -O1 -g"
clang $CF $SAN -ftrivial-auto-var-init=zero "$HERE/oracle/worker.c" -I"$HERE/oracle" -lm -o "$OUT/worker_asan_zero"
clang $CF $SAN -ftrivial-auto-var-init=pattern "$HERE/oracle/worker.c" -I"$HERE/oracle" -lm -o "$OUT/worker_asan_pattern"
clang $CF $SAN -DSTBI_NO_SIMD -ftrivial-auto-var-init=zero "$HERE/oracle/worker.c" -I"$HERE/oracle" -lm -o "$OUT/worker_nosimd_asan"
clang $CF $SAN -DSTBI_NO_SIMD -ftrivial-auto-var-init=pattern "$HERE/oracle/worker.c" -I"$HERE/oracle" -lm -o "$OUT/worker_nosimd_pattern"
clang $CF -O2 "$HERE/oracle/worker.c" -I"$HERE/oracle" -lm -o "$OUT/worker_release"
clang $CF -O2 -fwrapv -DSTBI_NO_SIMD -ftrivial-auto-var-init=zero "-DSTBI_MALLOC(sz)=calloc(1,(sz))" "-DSTBI_REALLOC(p,n)=realloc((p),(n))" "-DSTBI_FREE(p)=free((p))" "$HERE/oracle/worker.c" -I"$HERE/oracle" -lm -o "$OUT/worker_release_nosimd"
ls "$OUT"
