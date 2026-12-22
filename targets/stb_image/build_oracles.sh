#!/usr/bin/env bash
# Builds the upstream C implementation in the three oracle configurations (objects + public-API nm listing).
# Usage: build_oracles.sh [outdir]
set -eu
HERE="$(cd "$(dirname "$0")" && pwd)"; ROOT="$(cd "$HERE/../.." && pwd)"
OUT="${1:-$ROOT/build/stb_image/oracle}"; mkdir -p "$OUT"
U="$HERE/upstream"
CF="-I$U -w -fno-strict-aliasing"
clang -O2 $CF -c "$HERE/oracle/impl.c" -o "$OUT/impl_default.o"
clang -O2 $CF -DSTBI_NO_SIMD -c "$HERE/oracle/impl.c" -o "$OUT/impl_nosimd.o"
clang -O1 -g $CF -fsanitize=address,undefined -fno-sanitize-recover=undefined -fno-omit-frame-pointer -c "$HERE/oracle/impl.c" -o "$OUT/impl_asan.o"
clang -O1 -g $CF -DSTBI_NO_SIMD -fsanitize=address,undefined -fno-sanitize-recover=undefined -fno-omit-frame-pointer -c "$HERE/oracle/impl.c" -o "$OUT/impl_asan_nosimd.o"
ls -la "$OUT"/*.o
