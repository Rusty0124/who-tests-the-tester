#!/usr/bin/env bash
# make interop: build interop.c twice (original C implementation / Rust shim), check symbols with nm, run both
# over every corpus file and compare the dumped results byte for byte.
# Usage: interop.sh <libshim.a> <evidence-dir>
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"; ROOT="$(cd "$HERE/../../.." && pwd)"
SHIMLIB="$(readlink -f "$1")"; mkdir -p "$2"; EVD="$(cd "$2" && pwd)"
U="$ROOT/targets/stb_image/upstream"; W="$ROOT/build/stb_image/interop"; rm -rf "$W"; mkdir -p "$W/pub" "$W/out_c" "$W/out_rs"
n=$(grep -n '^#ifdef STB_IMAGE_IMPLEMENTATION' "$U/stb_image.h" | head -1 | cut -d: -f1)
head -n $((n-1)) "$U/stb_image.h" > "$W/pub/stb_image.h"
# rule 10: the Rust JPEG matches the scalar C (STBI_NO_SIMD); the default SSE2 C differs from its own scalar path on ~14% of JPEG files (evidence/stb_image/JPEG_STATUS.md). Set INTEROP_C_DEFS= to compare against the SSE2 build.
# 2026-10-16: the C side is built as the STATED equivalence target, clang -O2 -fwrapv -DSTBI_NO_SIMD, not the -O1
# build it used before. The committed evidence/stb_image/interop.txt was measured with -O1, so its numbers move the
# next time this runs (A8 run 5); that is expected and the reason A8 requires the change before run 5.
clang -O2 -fwrapv -g -w -DWITH_IMPL ${INTEROP_C_DEFS--DSTBI_NO_SIMD} -I"$U" "$HERE/interop.c" -lm -o "$W/interop_c" || exit 1
clang -O1 -g -w -I"$W/pub" "$HERE/interop.c" "$SHIMLIB" -lm -ldl -lpthread -o "$W/interop_rs" || exit 1
LOG="$EVD/interop.txt"; : > "$LOG"
fail=0
# symbol check: the Rust-backed binary must contain Rust symbols and no stb_image C decoder
c_syms=$(nm "$W/interop_c" | grep -c ' [tT] stbi__')
rs_c=$(nm "$W/interop_rs" | grep -c 'stbi__')
rs_rust=$(nm "$W/interop_rs" | grep -c 'stb_image_core')
rs_api=$(nm "$W/interop_rs" | grep -c ' T stbi_load_from_memory')
echo "nm: C build has $c_syms stbi__ decoder symbols; shim build has $rs_c stbi__ symbols, $rs_rust stb_image_core symbols, exports stbi_load_from_memory=$rs_api" | tee -a "$LOG"
[ "$c_syms" -gt 50 ] && [ "$rs_c" = 0 ] && [ "$rs_rust" -gt 0 ] && [ "$rs_api" = 1 ] && echo "nm-check: PASS" | tee -a "$LOG" || { echo "nm-check: FAIL" | tee -a "$LOG"; fail=1; }
# which files are in scope: families translated so far (png); others are reported separately
fam() { # magic-based family, independent of any harness code
  local f="$1" h; h=$(head -c 8 "$f" | od -An -tx1 | tr -d ' \n')
  case "$h" in 89504e470d0a1a0a) echo png; return;; ffd8*) echo jpeg; return;; 47494638*) echo gif; return;; 424d*) echo bmp; return;; 38425053*) echo psd; return;; 2321524144*|23?5247*) echo hdr; return;; 5380f634*) echo pic; return;; 5035*|5036*) echo pnm; return;; esac
  case "${f##*.}" in tga) echo tga;; *) echo unknown;; esac
}
TRANSLATED="${INTEROP_TRANSLATED:-$(tr "\n" " " < "$ROOT/targets/stb_image/translated_families.txt")}"
total=0; same=0; diff=0; unsupported=0
declare -A ftot fsame
while IFS= read -r f; do
  fm=$(fam "$f"); total=$((total+1)); ftot[$fm]=$(( ${ftot[$fm]:-0} + 1 ))
  b=$(echo "$f" | md5sum | cut -c1-12)
  ( cd "$(dirname "$f")" && timeout 120 "$W/interop_c" "$f" "$W/out_c/$b" ) >/dev/null 2>&1; rc1=$?
  ( cd "$(dirname "$f")" && timeout 120 "$W/interop_rs" "$f" "$W/out_rs/$b" ) >/dev/null 2>&1; rc2=$?
  if ! grep -qw "$fm" <<<"$TRANSLATED"; then unsupported=$((unsupported+1)); echo "UNSUPPORTED($fm) $f" >> "$LOG"; continue; fi
  if [ $rc1 = $rc2 ] && cmp -s "$W/out_c/$b" "$W/out_rs/$b"; then same=$((same+1)); fsame[$fm]=$(( ${fsame[$fm]:-0} + 1 )); echo "SAME($fm) $f" >> "$LOG"
  else diff=$((diff+1)); fail=1; echo "DIFF($fm) $f rc=$rc1/$rc2" | tee -a "$LOG"; fi
done < <(find "$ROOT/targets/stb_image/upstream/tests/pngsuite" "$ROOT/targets/stb_image/corpus" "$ROOT/targets/stb_image/upstream/data" "$ROOT/targets/stb_image/upstream/tests/pbm" "$ROOT/build/stb_image/gen_corpus" -type f \( -iname '*.png' -o -iname '*.jpg' -o -iname '*.gif' -o -iname '*.bmp' -o -iname '*.tga' -o -iname '*.psd' -o -iname '*.hdr' -o -iname '*.pic' -o -iname '*.pgm' -o -iname '*.ppm' \) 2>/dev/null | sort)
echo "interop: files=$total byte-identical=$same different=$diff unsupported(not translated)=$unsupported translated_families=$TRANSLATED" | tee -a "$LOG"
for k in "${!ftot[@]}"; do echo "  family $k: ${ftot[$k]} files, ${fsame[$k]:-0} identical" | tee -a "$LOG"; done
echo "RESULT: $([ $fail = 0 ] && echo PASS || echo FAIL)" | tee -a "$LOG"
exit $fail
