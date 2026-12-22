#!/usr/bin/env bash
# Builds the upstream C implementation in the oracle configurations (objects + public-API nm listing).
# Usage: build_oracles.sh [outdir]
set -eu
HERE="$(cd "$(dirname "$0")" && pwd)"; ROOT="$(cd "$HERE/../.." && pwd)"
OUT="${1:-$ROOT/build/cjson/oracle}"; mkdir -p "$OUT"
U="$HERE/upstream"
CF="-I$U -w -fno-strict-aliasing"
# the equivalence build (BENCHMARK.md, cJSON): clang -O2 -g, default configuration
clang -O2 -g $CF -c "$HERE/oracle/impl.c" -o "$OUT/impl_default.o"
clang -O1 -g $CF -fsanitize=address,undefined -fno-sanitize-recover=undefined -fno-omit-frame-pointer -c "$HERE/oracle/impl.c" -o "$OUT/impl_asan.o"
# public API: every global text symbol of the default build
nm "$OUT/impl_default.o" | awk '$2=="T"{print $3}' | sort -u > "$OUT/abi_inventory.txt"
ls -la "$OUT"/*.o; wc -l < "$OUT/abi_inventory.txt"
