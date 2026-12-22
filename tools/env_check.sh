#!/usr/bin/env bash
# Records tool versions into evidence/env/versions.txt (and flags missing tools).
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$ROOT/evidence/env/versions.txt"
mkdir -p "$ROOT/evidence/env"
{
  echo "date: $(date -Is)"
  echo "uname: $(uname -srm)"
  for t in clang llvm-config ld.lld cmake git python3 jq rustup cargo rustc c2rust; do
    if command -v "$t" >/dev/null; then echo "$t: $($t --version 2>&1 | head -1)"; else echo "$t: MISSING"; fi
  done
  for s in fuzz mutants kani clippy fmt; do
    if cargo "$s" --version >/dev/null 2>&1; then echo "cargo-$s: $(cargo "$s" --version 2>&1 | head -1)"; else echo "cargo-$s: MISSING"; fi
  done
  echo "toolchains: $(rustup toolchain list | tr '\n' ' ')"
} | tee "$OUT"
