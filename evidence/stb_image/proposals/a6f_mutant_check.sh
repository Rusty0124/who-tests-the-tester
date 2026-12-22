#!/bin/bash
# A6f triage: apply each class-K mutant to a scratch copy of core/src, rebuild, run the probe.
# Usage: place core_pristine/, mutate.py, vectors/, vectors_panic/, rustprobe/ under the scratch root and set BASE.
set -u
BASE=/home/l/.cache/triage21
CORE=$BASE/rustprobe/stb_image-core
PRIST=$BASE/core_pristine
export CARGO_TARGET_DIR=$BASE/target
LOG=$BASE/rustprobe/verify.log
OUT=$BASE/rustprobe/out
mkdir -p "$OUT"
: > "$LOG"

restore() { rm -rf "$CORE"; cp -a "$PRIST" "$CORE"; find "$CORE" -name '*.rs' -exec touch {} +; }
build() { ( cd "$BASE/rustprobe" && cargo build --release --offline ) >> "$LOG" 2>&1 || { echo "BUILD_FAIL" >> "$LOG"; exit 1; }; }

probe() {
  # $1 = mutant id, $2 = directory tag
  "$BASE/target/release/triage_probe" "$BASE/vectors$2" > "$OUT/$1$2.txt" 2>&1
  echo "probe_rc[$1$2]=$?" >> "$LOG"
}

echo "===== BASELINE (unmutated)" >> "$LOG"
restore
build
probe baseline ""
probe baseline "_panic"
echo "--- baseline (all but N03)" >> "$LOG"; cat "$OUT/baseline.txt" >> "$LOG"
echo "--- baseline (N03 only)" >> "$LOG"; cat "$OUT/baseline_panic.txt" >> "$LOG"

one() {
  id="$1"; file="$2"; line="$3"; old="$4"; new="$5"
  echo "===== $id  $file:$line  [$old] -> [$new]" >> "$LOG"
  restore
  python3 "$BASE/mutate.py" "$CORE/src/$file" "$line" "$old" "$new" >> "$LOG" 2>&1 || { echo "MUTATE_FAIL" >> "$LOG"; exit 1; }
  build
  probe "$id" ""
  probe "$id" "_panic"
  echo "--- diff vs baseline:" >> "$LOG"
  diff "$OUT/baseline.txt" "$OUT/$id.txt" >> "$LOG" 2>&1
  echo "--- diff_rc=$?" >> "$LOG"
  echo "--- N03 (panic vector):" >> "$LOG"
  grep -E "panicked|N03" "$OUT/$id""_panic.txt" >> "$LOG" 2>&1
}

one i427_39_plus   info.rs  427 'HDR_BUFLEN - 1' 'HDR_BUFLEN + 1'
one i427_39_div    info.rs  427 'HDR_BUFLEN - 1' 'HDR_BUFLEN / 1'
one i455_67_star   info.rs  455 'i64::MAX as i128 + 1' 'i64::MAX as i128 * 1'
one i536_18_eq     info.rs  536 'value > 214748364 ||' 'value == 214748364 ||'
one i536_18_ge     info.rs  536 'value > 214748364 ||' 'value >= 214748364 ||'
one i536_30_and    info.rs  536 '214748364 || (' '214748364 && ('
one i536_67_eq     info.rs  536 "as i8) > b'7'" "as i8) == b'7'"
one i536_67_lt     info.rs  536 "as i8) > b'7'" "as i8) < b'7'"
one i536_67_ge     info.rs  536 "as i8) > b'7'" "as i8) >= b'7'"
one j571_21_ge     jpeg.rs  571 'k as i32 > self.code_bits' 'k as i32 >= self.code_bits'
one j572_20_del    jpeg.rs  572 'return -1;' 'return 1;'

echo "ALL_DONE $(date -Is)" >> "$LOG"
