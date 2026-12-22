#!/usr/bin/env bash
# make interop: build interop.c twice (original C implementation / Rust shim), check symbols with nm, run both
# over every corpus file and compare the dumped results byte for byte.
# Usage: interop.sh <libshim.a> <evidence-dir>
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"; ROOT="$(cd "$HERE/../../.." && pwd)"
SHIMLIB="$(readlink -f "$1")"; mkdir -p "$2"; EVD="$(cd "$2" && pwd)"
U="$ROOT/targets/cjson/upstream"; W="$ROOT/build/cjson/interop"; rm -rf "$W"; mkdir -p "$W/out_c" "$W/out_rs"
clang -O1 -g -w -I"$U" "$HERE/interop.c" "$U/cJSON.c" -lm -o "$W/interop_c" || exit 1
clang -O1 -g -w -I"$U" "$HERE/interop.c" "$SHIMLIB" -lm -ldl -lpthread -o "$W/interop_rs" || exit 1
LOG="$EVD/interop.txt"; : > "$LOG"
fail=0
# symbol check: the Rust-backed binary must contain Rust symbols and no cJSON C internals
c_syms=$(nm "$W/interop_c" | grep -cE ' [tT] (parse_|print_)')
rs_c=$(nm "$W/interop_rs" | grep -cE ' [tT] (parse_value|print_value)$')
rs_rust=$(nm "$W/interop_rs" | grep -c 'cjson_core')
rs_api=$(nm "$W/interop_rs" | grep -c ' T cJSON_ParseWithLengthOpts')
echo "nm: C build has $c_syms parse_/print_ symbols; shim build has $rs_c C parse_value/print_value, $rs_rust cjson_core symbols, exports cJSON_ParseWithLengthOpts=$rs_api" | tee -a "$LOG"
[ "$c_syms" -gt 5 ] && [ "$rs_c" = 0 ] && [ "$rs_rust" -gt 0 ] && [ "$rs_api" = 1 ] && echo "nm-check: PASS" | tee -a "$LOG" || { echo "nm-check: FAIL" | tee -a "$LOG"; fail=1; }
total=0; same=0; diff=0
while IFS= read -r f; do
  total=$((total+1)); b=$(echo "$f" | md5sum | cut -c1-12)
  timeout 120 "$W/interop_c" "$f" "$W/out_c/$b" >/dev/null 2>&1; rc1=$?
  timeout 120 "$W/interop_rs" "$f" "$W/out_rs/$b" >/dev/null 2>&1; rc2=$?
  if [ $rc1 = $rc2 ] && cmp -s "$W/out_c/$b" "$W/out_rs/$b"; then same=$((same+1)); echo "SAME $f" >> "$LOG"
  else diff=$((diff+1)); fail=1; echo "DIFF $f rc=$rc1/$rc2" | tee -a "$LOG"; fi
done < <(find "$U/tests/inputs" "$U/fuzzing/inputs" "$ROOT/targets/cjson/corpus" -type f ! -name '*.expected' ! -name README.md 2>/dev/null | sort)
echo "interop: files=$total byte-identical=$same different=$diff" | tee -a "$LOG"
echo "RESULT: $([ $fail = 0 ] && echo PASS || echo FAIL)" | tee -a "$LOG"
exit $fail
