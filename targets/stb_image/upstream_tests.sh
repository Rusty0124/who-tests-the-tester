#!/usr/bin/env bash
exec 2> >(grep -v " Aborted " >&2)
# Runs the upstream stb_image test programs against an implementation.
# Usage: upstream_tests.sh <c|shim> <evidence-dir> [shim-lib.a]
#   c    : upstream header with the implementation (original C, default flags, -O2)
#   shim : upstream programs compiled against a PUBLIC-HEADER-ONLY copy of stb_image.h (declarations only) and linked to the Rust shim.
# Writes <evdir>/upstream_<impl>.json and a raw log. A "case" = one pngsuite row (png_regress) or one input file (image_test, fuzz_main).
set -u
IMPL="$1"; mkdir -p "$2"; EVD="$(cd "$2" && pwd)"; SHIMLIB="${3:-}"; [ -z "$SHIMLIB" ] || SHIMLIB="$(readlink -f "$SHIMLIB")"
HERE="$(cd "$(dirname "$0")" && pwd)"; ROOT="$(cd "$HERE/../.." && pwd)"
U="$HERE/upstream"; W="$ROOT/build/stb_image/upstream_$IMPL"; rm -rf "$W"; mkdir -p "$W" "$EVD"
LOG="$EVD/upstream_$IMPL.log"; : > "$LOG"; CASES="$EVD/upstream_${IMPL}_cases.tsv"; : > "$CASES"
CF="-O2 -w -I$U -I$U/deprecated"
if [ "$IMPL" = shim ]; then
  mkdir -p "$W/pub"
  # public header = everything before the implementation section (declarations only)
  n=$(grep -n '^#ifdef STB_IMAGE_IMPLEMENTATION' "$U/stb_image.h" | head -1 | cut -d: -f1)
  head -n $((n-1)) "$U/stb_image.h" > "$W/pub/stb_image.h"
  CF="-O2 -w -I$W/pub -I$U -I$U/deprecated"
  LINK="$SHIMLIB -lm -ldl -lpthread"
else LINK="-lm"; fi
res() { echo "$1"; }
declare -A S   # program -> "cases pass fail status"
# --- test_png_regress: regenerates pngsuite/ref_results.csv; each row must equal the checked-in row
mkdir -p "$W/regress"; cp -r "$U/tests/pngsuite" "$W/regress/"; cp -r "$U/deprecated" "$W/regress/"; cp "$U/tests/pngsuite/ref_results.csv" "$W/ref_expected.csv"
if clang $CF -include stdio.h "$U/tests/test_png_regress.c" $LINK -o "$W/png_regress" >> "$LOG" 2>&1; then
  ( cd "$W/regress" && timeout 300 "$W/png_regress" >> "$LOG" 2>&1 ); rc=$?
  total=$(($(wc -l < "$W/ref_expected.csv")-1)); pass=0
  # compare row by row (the program sorts files by name; same order as the checked-in csv)
  pass=$(paste -d'\n' <(tail -n +2 "$W/ref_expected.csv") <(tail -n +2 "$W/regress/pngsuite/ref_results.csv") | awk 'NR%2==1{a=$0;next}{if(a==$0)p++}END{print p+0}')
  paste -d'\t' <(tail -n +2 "$W/ref_expected.csv" | cut -d, -f1) <(paste -d'\n' <(tail -n +2 "$W/ref_expected.csv") <(tail -n +2 "$W/regress/pngsuite/ref_results.csv") | awk 'NR%2==1{a=$0;next}{print (a==$0)?"PASS":"FAIL"}') | sed 's/^/png_regress\t/' >> "$CASES"
  S[png_regress]="$total $pass $((total-pass)) rc=$rc"
else S[png_regress]="0 0 0 build_failed"; fi
# --- image_test: one invocation per input file (asserts that loads succeed; exit 0 = pass)
CORPUS="$ROOT/targets/stb_image/corpus"
inputs=$(find "$ROOT/targets/stb_image/corpus/libjpeg-turbo-testimages" "$U/tests/pngsuite/primary" "$U/tests/pbm" "$U/data" -type f \( -iname '*.png' -o -iname '*.jpg' -o -iname '*.bmp' -o -iname '*.ppm' -o -iname '*.pgm' \) | sort)
if clang $CF "$U/tests/image_test.c" "$U/tests/image_write_test.c" $LINK -o "$W/image_test" >> "$LOG" 2>&1; then
  mkdir -p "$W/it/output"; total=0; pass=0
  for f in $inputs; do total=$((total+1)); ( cd "$W/it" && timeout 60 "$W/image_test" "$f" >> "$LOG" 2>&1 ) & wait $! 2>/dev/null; rc=$?
    if [ $rc = 0 ]; then pass=$((pass+1)); echo -e "image_test\t$f\tPASS" >> "$CASES"; else echo "image_test FAIL: $f" >> "$LOG"; echo -e "image_test\t$f\tFAIL" >> "$CASES"; fi; done
  S[image_test]="$total $pass $((total-pass)) ok"
else S[image_test]="0 0 0 build_failed"; fi
# --- stbi_read_fuzzer via fuzz_main (one run per file)
if clang $CF "$U/tests/fuzz_main.c" "$U/tests/stbi_read_fuzzer.c" $LINK -o "$W/image_fuzzer" >> "$LOG" 2>&1; then
  total=0; pass=0
  for f in $(printf "%s\n" $inputs $(find "$U/tests/pngsuite" -name '*.png') | sort -u); do total=$((total+1)); if timeout 60 "$W/image_fuzzer" "$f" >> "$LOG" 2>&1; then pass=$((pass+1)); echo -e "stbi_read_fuzzer\t$f\tPASS" >> "$CASES"; else echo -e "stbi_read_fuzzer\t$f\tFAIL" >> "$CASES"; fi; done
  S[stbi_read_fuzzer]="$total $pass $((total-pass)) ok"
else S[stbi_read_fuzzer]="0 0 0 build_failed"; fi
# --- test_png_paeth: pure-C Paeth equivalence check; does not call stb_image at all -> 0 stb_image test cases
if clang -O2 -w "$U/tests/test_png_paeth.c" -o "$W/paeth" >> "$LOG" 2>&1 && timeout 60 "$W/paeth" >> "$LOG" 2>&1; then S[test_png_paeth]="0 0 0 no_stbi_calls(standalone_pass)"; else S[test_png_paeth]="0 0 0 fail"; fi
# --- compile-only / internal programs: they instantiate the implementation (STB_IMAGE_STATIC / static inline) -> "internal"
S[test_image]="0 0 0 internal(STB_IMAGE_STATIC)"
S[test_c_compilation]="0 0 0 compile_only"
{
  echo '{"impl":"'"$IMPL"'","programs":{'
  first=1; for k in png_regress image_test stbi_read_fuzzer test_png_paeth test_image test_c_compilation; do
    set -- ${S[$k]}; [ $first = 1 ] || echo ","; first=0
    printf '"%s":{"cases":%s,"pass":%s,"fail":%s,"note":"%s"}' "$k" "$1" "$2" "$3" "$4"
  done; echo '}}'
} > "$EVD/upstream_$IMPL.json"
jq -c . "$EVD/upstream_$IMPL.json"
