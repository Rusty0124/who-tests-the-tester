#!/usr/bin/env bash
# Transpile the upstream C with c2rust into targets/<t>/c2rust_base (baseline + proof reference only; never part of the core).
# Usage: c2rust.sh heatshrink
set -u
export RUSTUP_AUTO_INSTALL=0 RUSTUP_TOOLCHAIN=stable
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
T="$1"; D="$ROOT/targets/$T/c2rust_base"
cd "$D" || exit 1
rm -rf raw && c2rust transpile compile_commands.json -o raw -e > "$ROOT/evidence/$T/c2rust_transpile.log" 2>&1
rm -f raw/rust-toolchain.toml
mkdir -p src && cp raw/src/*.rs src/
# `mangled` feature: drop #[no_mangle] so the transpilation can coexist with the shim in one binary (benchmarks)
sed -i 's/^#\[no_mangle\]/#[cfg_attr(not(feature = "mangled"), no_mangle)]/' src/*.rs
sed -i 's/^#!\[feature(raw_ref_op)\]//' raw/lib.rs
echo "transpiled: $(ls src)"
