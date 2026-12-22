#!/usr/bin/env bash
# Equivalence spot-check: for each mutant, verify the token/column, apply it in the
# scratch tree, rebuild and run the probe test. One raw log per mutant in /tmp.
# The measurement-locked repo tree (/home/l/overnight-rust-2-clone) is never touched.
set -u
SC=/home/l/.cache/equiv-spotcheck
MUT=$SC/probe/equiv_spotcheck_mutate.py

one() {
  local tag="$1"
  local which="$2"
  local log="/tmp/spot_run_$tag.log"
  {
    echo "=== tag=$tag which=$which date=$(date -Is)"
    echo "--- scratch tree: $SC"
    if [ "$which" = none ]; then
      echo "--- pristine: no mutation applied"
      python3 "$MUT" restore --which all
    else
      echo "--- pristine restore, then apply (token + column checked before writing)"
      python3 "$MUT" restore --which all

      python3 "$MUT" apply --which "$which"
      echo "apply_rc=$?"
    fi
    echo "--- mutated/running source lines"
    echo "info.rs:30   $(sed -n '30p' "$SC/targets/stb_image/core/src/info.rs")"
    echo "info.rs:392  $(sed -n '392p' "$SC/targets/stb_image/core/src/info.rs")"
    echo "info.rs:395  $(sed -n '395p' "$SC/targets/stb_image/core/src/info.rs")"
    echo "jpeg.rs:98   $(sed -n '98p' "$SC/targets/stb_image/core/src/jpeg.rs")"
    echo "--- cargo test (rebuilds the mutated core, then runs the probe)"
    cd "$SC"
    env SB_PROBE_DIR="$SC/probe/inputs" SB_ROOT="$SC" cargo test --profile fastcheck -p stb_image-harness --test equiv_spotcheck -- --nocapture --test-threads=1
    echo "test_rc=$?"
  } > "$log" 2>&1
  if grep -qF 'could not compile' "$log" || grep -qF 'error[E' "$log"; then
    echo "$tag BUILD_FAILED log=$log"
    return 1
  fi
  echo "$tag log=$log"
  return 0
}

python3 "$MUT" restore --which all
one baseline_pristine none
one m_info30 info30
one m_info392 info392
one m_jpeg98 jpeg98
one m_bmp_ctrl bmp_ctrl
python3 "$MUT" restore --which all
echo ALL_DONE
