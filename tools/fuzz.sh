#!/usr/bin/env bash
# Differential fuzzing: one libFuzzer target per format family, all run concurrently for the same wall time.
# Usage: fuzz.sh <target> <minutes> [forks-per-target]    (stb_image: targets fuzz_<name> listed in fuzz/Cargo.toml)
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
T="$1"; MIN="${2:-30}"; FORKS="${3:-2}"
FZ="$ROOT/targets/$T/fuzz"; EVD="$ROOT/evidence/$T"; mkdir -p "$EVD"
SEC=$((MIN*60))
GC="$ROOT/build/$T/gen_corpus/jpeg"
if [ ! -d "$GC" ] || [ -z "$(ls -A "$GC" 2>/dev/null)" ]; then
  echo "fuzz.sh: missing $GC; copy evidence/stb_image/gen_corpus_jpeg_a8b/*.jpg there; refusing to regenerate with the freeze generator" >&2
  exit 1
fi
cd "$FZ" || exit 1
cargo +nightly fuzz build --fuzz-dir . 2>&1 | tail -2
declare -A FAMS=( [fuzz_png]=png [fuzz_jpeg]=jpeg [fuzz_gif]=gif [fuzz_bmp_tga]=bmp,tga [fuzz_misc]=psd,hdr,pic,pnm )
pids=()
for bin in $(grep -A1 '^\[\[bin\]\]' Cargo.toml | grep '^name' | cut -d'"' -f2); do
  work="$ROOT/build/${T}_fuzz/$bin"; art="$ROOT/build/${T}_fuzz_artifacts/$bin/$(date +%s)"; mkdir -p "$work" "$art"
  python3 -I "$FZ/make_seeds.py" "${FAMS[$bin]}" "$work" > /dev/null
  dict="$FZ/${bin#fuzz_}.dict"; dopt=""; [ -f "$dict" ] && dopt="-dict=$dict"
  : > "$EVD/fuzz_$bin.log"
  echo "start $(date -Is) minutes=$MIN forks=$FORKS" >> "$EVD/fuzz_$bin.log"
  ( ASAN_OPTIONS=allocator_may_return_null=1:detect_leaks=0:max_allocation_size_mb=3072:malloc_fill_byte=0:max_malloc_fill_size=2147483648 timeout $((SEC+600)) cargo +nightly fuzz run --fuzz-dir . "$bin" "$work" -- -max_total_time=$SEC -timeout=20 -max_len="${FUZZ_MAX_LEN:-4096}" -fork=$FORKS -ignore_crashes=1 -artifact_prefix=$art/ -print_final_stats=1 -rss_limit_mb=6144 $dopt >> "$EVD/fuzz_$bin.log" 2>&1
    echo "artifacts: $(ls $art | wc -l)" >> "$EVD/fuzz_$bin.log"; echo "end $(date -Is)" >> "$EVD/fuzz_$bin.log" ) &
  pids+=($!)
done
wait "${pids[@]}"
python3 -I "$ROOT/tools/fuzz_summary.py" "$T"
