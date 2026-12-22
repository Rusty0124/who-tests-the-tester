#!/usr/bin/env bash
# Anti-cheating checks for a target. Usage: verify_anticheat.sh <name>
# Fails if the core crate contains unsafe, links C, or has cc/bindgen deps; checks shim SAFETY comments;
# checks the oracle is the upstream C.
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
T="${1:?target}"
CORE="$ROOT/targets/$T/core"
SHIM="$ROOT/targets/$T/shim"
OUT="$ROOT/evidence/$T/anticheat.txt"
fail=0

chk(){ case "$2" in
  ok)   echo "PASS $1" ;;
  skip) echo "SKIP $1: $3" ;;
  *)    echo "FAIL $1: $3"; fail=1 ;;
esac; }

mkdir -p "$ROOT/build" "$(dirname "$OUT")"

{
echo "anticheat $T $(date -Is)"

grep -q '^#!\[forbid(unsafe_code)\]' "$CORE/src/lib.rs" && chk "core forbids unsafe_code" ok || chk "core forbids unsafe_code" bad "attribute missing"
n=$(grep -rnE '\bunsafe\b' "$CORE/src" | grep -vE '^\S+:[0-9]+:\s*(//|\*)' | grep -vE '^\S+:[0-9]+:\s*#!\[forbid\(unsafe_code\)\]' | wc -l)
[ "$n" = 0 ] && chk "core has zero 'unsafe' tokens" ok || chk "core has zero 'unsafe' tokens" bad "$n occurrences"
n=$(grep -rnE 'extern\s+"C"|#\[link|#\[no_mangle\]' "$CORE/src" | wc -l)
[ "$n" = 0 ] && chk "core has no extern \"C\"/#[link]/#[no_mangle]" ok || chk "core has no extern C" bad "$n"
n=$(grep -nE '^\s*(cc|bindgen|libc|[a-z0-9_-]*-sys)\s*=' "$CORE/Cargo.toml" | wc -l)
[ "$n" = 0 ] && chk "core Cargo.toml has no cc/bindgen/libc/-sys deps" ok || chk "core deps" bad "$n"
n=$(awk '/^\[(dependencies|build-dependencies|dev-dependencies)\]/{f=1;next} /^\[/{f=0} f && NF && $0 !~ /^#/' "$CORE/Cargo.toml" | wc -l)
n2=$(grep -cE '^\[(dependencies|build-dependencies)\.' "$CORE/Cargo.toml")
[ "$n" = 0 ] && [ "$n2" = 0 ] && chk "core has no dependencies at all" ok || chk "core has no dependencies at all" bad "$n lines / $n2 tables"
n=$(grep -rnE '#\[path|include!|include_str!|include_bytes!' "$CORE/src" | wc -l)
[ "$n" = 0 ] && chk "core has no #[path]/include! of outside code" ok || chk "core include" bad "$n"
[ ! -f "$CORE/build.rs" ] && chk "core has no build.rs" ok || chk "core has no build.rs" bad "build.rs exists"
cargo tree -p "$(grep -m1 '^name' "$CORE/Cargo.toml" | cut -d'"' -f2)" --manifest-path "$ROOT/Cargo.toml" -e normal,build 2>"$ROOT/build/cargo_tree.err" >"$ROOT/build/cargo_tree.out"; [ -s "$ROOT/build/cargo_tree.out" ] || chk "cargo tree ran" bad "no output"
grep -qE '\b(cc|bindgen|libc) v' "$ROOT/build/cargo_tree.out" && chk "core dep tree free of cc/bindgen/libc" bad "found" || chk "core dep tree free of cc/bindgen/libc" ok
# shim: every unsafe block needs a SAFETY comment within 3 lines above (or same line)
if [ -d "$SHIM/src" ]; then
  missing=$(python3 -I "$ROOT/tools/unsafe_map.py" --check "$SHIM/src" 2>&1)
  [ -z "$missing" ] && chk "shim: every unsafe block has // SAFETY:" ok || chk "shim SAFETY comments" bad "$missing"
fi
# core must not use raw pointers, std::arch (SIMD is unsafe), or reference c2rust output
n=$(grep -rnE '\*(const|mut) [A-Za-z_]' "$CORE/src" | grep -vE '^\S+:[0-9]+:\s*//' | wc -l)
[ "$n" = 0 ] && chk "core has no raw-pointer types" ok || chk "core has no raw-pointer types" bad "$n occurrences"
n=$(grep -rnE '(std|core)::arch|target_feature|asm!' "$CORE/src" | grep -vE '^\S+:[0-9]+:\s*//' | wc -l)
[ "$n" = 0 ] && chk "core has no std::arch / asm" ok || chk "core has no std::arch / asm" bad "$n occurrences"
n=$(grep -rniE 'c2rust' "$CORE/src" "$CORE/Cargo.toml" | wc -l)
[ "$n" = 0 ] && chk "core does not reference c2rust output" ok || chk "core does not reference c2rust output" bad "$n"
# harness: no unsafe at all (FFI to the shim happens in the C worker process)
if [ -d "$ROOT/targets/$T/harness/src" ]; then
  n=$(grep -rnE '\bunsafe\b' "$ROOT/targets/$T/harness/src" | grep -vE '^\S+:[0-9]+:\s*//' | wc -l)
  [ "$n" = 0 ] && chk "harness has no unsafe" ok || chk "harness has no unsafe" bad "$n"
fi
# oracle: harness build.rs must compile files from ../upstream and nothing else
if grep -q 'upstream' "$ROOT/targets/$T/harness/build.rs" && ! grep -qE 'core/src|shim/src|--features' "$ROOT/targets/$T/harness/build.rs"; then
  oracle_ok=0
  for h in $(grep -rhoE '#include\s+"[^"]+"' "$ROOT/targets/$T/oracle" 2>/dev/null | sed -E 's/#include\s+"([^"]+)"/\1/'); do
    if [ -f "$ROOT/targets/$T/upstream/$h" ]; then
      oracle_ok=1
      break
    fi
  done
  if [ $oracle_ok = 1 ]; then
    chk "harness oracle compiled from upstream C" ok
  else
    chk "harness oracle compiled from upstream C" bad "no upstream header include found"
  fi
else
  chk "harness oracle compiled from upstream C" bad "build.rs"
fi
# upstream is untouched: compare with pinned vendor copy
if [ -d "$ROOT/vendor-src" ]; then
  declare -A VENDOR_SRC=( [stb_image]=stb )
  src="${VENDOR_SRC[$T]:-$T}"
  if [ -d "$ROOT/vendor-src/$src" ]; then
    d=$(diff -rq --exclude=.git --exclude=UPSTREAM_SHA \
          "$ROOT/vendor-src/$src" "$ROOT/targets/$T/upstream" 2>&1 | wc -l)
    [ "$d" = 0 ] && chk "upstream copy identical to vendor-src" ok \
                 || chk "upstream copy identical to vendor-src" bad "$d differences"
  else
    chk "upstream copy identical to vendor-src" skip "no vendor-src/$src for $T"
  fi
fi
} > >(tee "$OUT")
wait
exit $fail