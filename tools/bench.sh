#!/usr/bin/env bash
# Performance: Rust core/shim vs upstream C (in-process, same bytes), plus c2rust via a C driver. Usage: bench.sh <target>
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"; cd "$ROOT"; T="${1:-stb_image}"; EVD="evidence/$T"
cargo build --profile bench -q -p stb_image-bench || exit 1
BIN=target/release/sbbench
rm -rf build/$T/bench_images; "$BIN" --dump-images build/$T/bench_images
"$BIN" "$EVD/bench.json" | tee "$EVD/bench.log"
# cross-check with a C timing driver (public API only): C -O2, shim, c2rust
U=targets/$T/upstream; B=build/$T/bench_ext; mkdir -p $B/pub
n=$(grep -n '^#ifdef STB_IMAGE_IMPLEMENTATION' $U/stb_image.h | head -1 | cut -d: -f1); head -n $((n-1)) $U/stb_image.h > $B/pub/stb_image.h
clang -O2 -w -DWITH_IMPL -I$U targets/$T/bench/bench_ext.c -lm -o $B/ext_c || exit 1
SHIM=$(ls target/bench/libstb_image_shim.a target/release/libstb_image_shim.a 2>/dev/null | head -1)
cargo build --profile bench -q -p stb_image-shim; SHIM=target/release/libstb_image_shim.a
clang -O2 -w -I$B/pub targets/$T/bench/bench_ext.c "$SHIM" -lm -ldl -lpthread -o $B/ext_shim || exit 1
if [ -f targets/$T/c2rust_base/target/release/libstb_image_c2rust.a ]; then
  clang -O2 -w -I$B/pub targets/$T/bench/bench_ext.c targets/$T/c2rust_base/target/release/libstb_image_c2rust.a -lm -ldl -lpthread -o $B/ext_c2rust || exit 1
fi
for i in c shim c2rust; do [ -x $B/ext_$i ] && $B/ext_$i build/$T/bench_images > $EVD/bench_ext_$i.txt; done
python3 -I tools/bench_summary.py "$T"
