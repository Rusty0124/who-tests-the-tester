#!/usr/bin/env bash
# A8 driver. Usage: tools/a8.sh <oom|corpus|lock|run2|run3|crosscheck|run6|run6check|speed|interop|upstream|threaded|fuzz|fuzzcheck|unsafe|lint|report_prephaseb|tagcheck_prephaseb|run2b|run3b|oomreplayb|speedb|report|tagcheck|trace|check>
# Every step: checks its preconditions, runs, gates where relevant, writes the full log to
# evidence/stb_image/a8_logs/, and prints EXACTLY ONE final line: PASS or STOP: <reason>.
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"; cd "$ROOT" || exit 1
SUB="${1:-}"
LOGDIR="evidence/stb_image/a8_logs"; mkdir -p "$LOGDIR"
TS="$(date +%Y%m%d-%H%M%S)"; LOG="$LOGDIR/${SUB:-none}-$TS.log"
FREEZE="$HOME/freeze-commit.txt"
exec 3>&1
exec >>"$LOG" 2>&1
echo "== a8 $SUB $TS =="
echo "head: $(git log --oneline -1)"
stop() { echo "STOP: $*" | tee -a "$LOG" >&3; exit 1; }
pass() {
  local m; m="$(marker "$SUB")"
  echo "$SUB: PASS ($m)" >> "$LOG"; echo "$TS" > "$m"; echo "PASS" >&3; exit 0
}
need_clean() { [ -z "$(git status --porcelain --untracked-files=no)" ] || stop "tracked files are not clean"; }
lock_state() { tools/measurement_lock.sh status 2>&1 | head -1; }
lock_base() { tools/measurement_lock.sh status 2>&1 | sed -n "s/^base: //p"; }
# Markers are keyed by a content hash of the measured paths at HEAD, not by HEAD itself:
# commits to evidence, tools or docs keep earlier steps valid; a change to measured code does not.
# The bare markers from the 2026-10-18 attempt are left in place as evidence and never satisfy need_prev.
freeze_key() {
  local s
  s="$(git rev-parse HEAD:targets/stb_image/core HEAD:targets/stb_image/harness HEAD:targets/stb_image/oracle HEAD:verimun-diff HEAD:Cargo.toml)" || return 1
  printf '%s\n' "$s" | sha256sum | cut -c1-12
}
marker() { printf '%s/%s.%s.pass\n' "$LOGDIR" "$1" "$KEY"; }
# Derived outputs (report, trace, tagcheck) are not measurements: they are regenerated for each
# HEAD and keyed by the short HEAD sha, so a new commit never inherits a PASS it did not produce.
HEADKEY="$(git rev-parse --short=12 HEAD)"
marker_head() { printf '%s/%s.%s.pass\n' "$LOGDIR" "$1" "$HEADKEY"; }
pass_head() { local m; m="$(marker_head "$SUB")"; echo "$SUB: PASS ($m)" >> "$LOG"; echo "$TS" > "$m"; echo "PASS" >&3; exit 0; }
need_prev_head() { local m; m="$(marker_head "$1")"; [ -f "$m" ] || stop "previous step $1 has not passed at HEAD $HEADKEY (missing $m)"; }
need_lock_off() { [ "$(lock_state)" = "no lock" ] || stop "MEASUREMENT_LOCK is on"; }
need_lock_on() { [ -f MEASUREMENT_LOCK ] || stop "MEASUREMENT_LOCK is not on"; }
need_freeze() { [ -f "$FREEZE" ] || stop "no freeze commit at $FREEZE"; [ "$(lock_base)" = "$(cat "$FREEZE")" ] || stop "lock base does not match the freeze commit"; }
need_prev() { local m; m="$(marker "$1")"; [ -f "$m" ] || stop "previous step $1 has not passed for this freeze (missing $m)"; }
divs() { grep -o '"divergences":[0-9]*' "$1" | head -1 | cut -d: -f2; }
# A8b: verimun-diff is fail-fast. A concurrent test that sees the static FAILED aborts with
# "<test>: only N comparisons" after another test has already found a real failure. That is
# not a zero-comparison run. A log is an offender only when the only-N line has no real
# failure beside it.
log_has_real_failure() {
  local l="$1"
  grep -qE 'divergences:|assertion .*failed' "$l" && return 0
  awk '/panicked at /{getline; if ($0 !~ /: only [0-9]+ comparisons$/) {found=1; exit}} END{exit found?0:1}' "$l"
}
stamp_result() {
  local out="$1" oracle="$2"
  {
    echo "result: $out"
    echo "sbdiff_sha256: $(sha256sum target/fastcheck/sbdiff | cut -d' ' -f1)"
    echo "workers:"
    sha256sum build/stb_image/workers/worker_* 2>/dev/null || true
    echo "oracle: $oracle"
    echo "oracle_flags: -O2 -fwrapv -DSTBI_NO_SIMD -ftrivial-auto-var-init=zero -DSTBI_MALLOC(sz)=calloc(1,(sz)) -DSTBI_REALLOC(p,n)=realloc((p),(n)) -DSTBI_FREE(p)=free((p))"
  } > "$out.stamp.txt"
}
verify_corpus_evidence() {
  local ev="$1" cn hdr live
  sha256sum -c "$ev" >> "$LOG" 2>&1 || return 1
  cn=$(grep -cE '^[0-9a-f]{64}  ' "$ev")
  [ "$cn" -eq 400 ] || return 1
  hdr=$(sed -n 's/^# file count: //p' "$ev")
  [ "$hdr" = "$cn" ] || return 1
  live=$(find build/stb_image/gen_corpus/jpeg -maxdepth 1 -type f -name '*.jpg' 2>/dev/null | wc -l)
  [ "$live" -eq 400 ] || return 1
  return 0
}

KEY="$(freeze_key)" || stop "cannot compute the frozen-path key at HEAD"

case "$SUB" in
corpus)
  need_clean; need_lock_off
  GC=build/stb_image/gen_corpus/jpeg
  N=$(find "$GC" -maxdepth 1 -type f -name '*.jpg' 2>/dev/null | wc -l)
  [ "$N" -eq 400 ] || stop "generated JPEG corpus has $N files, expected 400 at $GC"
  OUT=evidence/stb_image/gen_corpus_jpeg_a8b.sha256
  if [ -e "$OUT" ]; then
    verify_corpus_evidence "$OUT" || stop "existing corpus evidence does not verify; refusing to overwrite it"
    echo "corpus: existing evidence verified ($OUT)" >> "$LOG"
    pass
  fi
  {
    echo "# generated JPEG corpus for the A8b freeze"
    echo "# file count: $N"
    sha256sum "$GC"/*.jpg
  } > "$OUT"
  echo "corpus: $N files hashed into $OUT" >> "$LOG"
  pass ;;
oom)
  need_clean; need_lock_off
  ART=evidence/stb_image/oom/oom-6b0c7bc3
  [ -f "$ART" ] || stop "OOM artifact missing"
  [ "$(sha256sum "$ART" | cut -d' ' -f1)" = "4e7236f9370897c71620178dfdee3ca93ea9db4c6ca49ff216ef1b7cedbe1d20" ] || stop "OOM artifact hash changed"
  # A8b: the old oom_replay.jsonl came from the broken worker (its 84 requests include internal ops);
  # keep it as evidence and write the fixed replay to a new file.
  OUT=evidence/stb_image/oom_replay_a8b.jsonl
  if [ -e "$OUT" ]; then
    echo "oom: reusing existing $OUT (verify-only; move it aside for a fresh replay)" >> "$LOG"
  else
    SB_ORACLE=release_nosimd bash -c "ulimit -v 2097152; exec target/fastcheck/sbdiff corpus --file $ART --subject core --label oom-replay --json $OUT --quiet" || true
  fi
  [ -s "$OUT" ] || stop "no result line from the replay"
  echo "aggregate: $(grep -m1 '\"divergences\"' "$OUT")"
  SAMPLE="$(grep -m1 '\"divergence\"' "$OUT" || true)"; echo "sample: $SAMPLE"
  D="$(divs "$OUT")"
  if [ "${D:-x}" = "0" ]; then echo "criterion 4: not reproduced outside the fuzzer (C and Rust agree under the cap)" >> "$LOG"; pass; fi
  case "$SAMPLE" in
    *"null_result c=false rust=true"*) stop "the C decoded and Rust failed: Rust defect" ;;
    *"null_result c=true rust=false"*) echo "C failed to allocate and Rust decoded: criterion 4 is not violated (Rust is not worse than the C)" >> "$LOG"; pass ;;
    *) stop "divergence without a recognised null_result pattern" ;;
  esac ;;
lock)
  need_clean; need_lock_off; need_prev corpus; need_prev oom
  # The committed corpus evidence must match the live 400 files before the lock is taken.
  CORPUS_EV=evidence/stb_image/gen_corpus_jpeg_a8b.sha256
  git ls-files --error-unmatch "$CORPUS_EV" >> "$LOG" 2>&1 || stop "corpus evidence is not committed: $CORPUS_EV"
  [ -z "$(git status --porcelain -- "$CORPUS_EV")" ] || stop "corpus evidence has uncommitted changes: $CORPUS_EV"
  verify_corpus_evidence "$CORPUS_EV" || stop "committed gen-corpus evidence failed verification (see $LOG)"
  git rev-parse HEAD > "$FREEZE"
  tools/measurement_lock.sh on targets/stb_image/oracle verimun-diff >> "$LOG" 2>&1
  B="$(lock_base)"; [ "$B" = "$(cat "$FREEZE")" ] || stop "lock base $B != freeze commit $(cat "$FREEZE")"
  echo "freeze commit: $B" >> "$LOG"
  pass ;;
run2)
  need_clean; need_lock_on; need_freeze; need_prev lock
  OUT=evidence/stb_image/png_gen1m_a8b.jsonl; [ -e "$OUT" ] && stop "output already exists: $OUT (refusing to overwrite evidence)"
  SB_ORACLE=release_nosimd target/fastcheck/sbdiff gen --subject core --cases 1000000 --seed 7 --label png-1m --json "$OUT" --quiet || stop "run 2 (PNG 1M) failed to execute"
  [ -s "$OUT" ] || stop "run 2 produced no result line"
  python3 -I tools/check_family_counts.py "$OUT" --baseline evidence/stb_image/png_gen1m.jsonl --allow png:divergences=-273 >> "$LOG" 2>&1 || stop "run 2 per-family gate failed (see $LOG)"
  pass ;;
run3)
  need_clean; need_lock_on; need_freeze; need_prev run2
  OUT=evidence/stb_image/jpeg_gen1m_a8b.jsonl; [ -e "$OUT" ] && stop "output already exists: $OUT (refusing to overwrite evidence)"
  SB_ORACLE=release_nosimd target/fastcheck/sbdiff genjpeg --subject core --cases 1000000 --seed 7 --label jpeg-1m --json "$OUT" --quiet || stop "run 3 (JPEG 1M) failed to execute"
  [ -s "$OUT" ] || stop "run 3 produced no result line"
  python3 -I tools/check_family_counts.py "$OUT" --baseline evidence/stb_image/jpeg_gen1m_v01.jsonl --allow jpeg:divergences=-1 --allow jpeg:unsupported=+1 --allow jpeg:compared=-1 >> "$LOG" 2>&1 || stop "run 3 per-family gate failed (see $LOG)"
  pass ;;
crosscheck)
  need_clean; need_lock_on; need_freeze; need_prev_head trace
  OUT=evidence/stb_image/png_gen1m_asan_a8b.jsonl; [ -e "$OUT" ] && stop "output already exists: $OUT (refusing to overwrite evidence)"
  target/fastcheck/sbdiff gen --subject core --cases 1000000 --seed 7 --label png-1m-asan --json "$OUT" --quiet || stop "cross-check run failed to execute"
  [ -s "$OUT" ] || stop "cross-check produced no result line"
  D="$(divs "$OUT")"; [ "${D:-x}" = "0" ] || stop "cross-check found ${D:-?} divergences against the sanitized default"
  pass ;;
trace)
  need_clean; need_lock_on; need_freeze; need_prev_head report
  OUT=evidence/stb_image/trace_$HEADKEY.txt
  python3 tools/trace_numbers.py README.md MORNING.md > "$OUT" 2>&1 || stop "untraced number(s) (see $OUT)"
  cat "$OUT" >> "$LOG"
  pass_head ;;
run6)
  need_clean; need_lock_on; need_freeze; need_prev run3
  # sanity gate 1 (A8 INVALID, 2026-10-19): the unmutated harness suite must pass in a scratch copy before any campaign.
  PRE="$HOME/.cache/verimun-a8-scratch/precheck"; rm -rf "$PRE"; mkdir -p "$PRE"
  PRE_LOG="$HOME/.cache/verimun-a8-scratch/precheck-diff-smoke.log"
  rsync -a --exclude target --exclude .git "$ROOT/" "$PRE/" >> "$LOG" 2>&1
  ( cd "$PRE" && cargo test --profile fastcheck -p stb_image-harness --test diff_smoke -- --nocapture ) > "$PRE_LOG" 2>&1
  RC_PRE=$?
  cat "$PRE_LOG" >> "$LOG"
  [ "$RC_PRE" -eq 0 ] || stop "pre-check: the unmutated harness suite fails in the scratch copy (see $PRE_LOG)"
  grep -Eq 'test result: ok\. 14 passed; 0 failed;' "$PRE_LOG" || stop "pre-check: diff_smoke did not report 14 passed; 0 failed (see $PRE_LOG)"
  if grep -q 'only 0' "$PRE_LOG"; then stop "pre-check: the unmutated suite reported zero comparisons (see $PRE_LOG)"; fi
  mkdir -p "$HOME/.cache/verimun-a8-scratch"
  TMPDIR="$HOME/.cache/verimun-a8-scratch" CARGO_INCREMENTAL=0 cargo mutants -p stb_image-core \
    --test-package stb_image-harness --test-package stb_image-core --profile fastcheck \
    -j 2 --timeout-multiplier 6 --minimum-test-timeout 730 --build-timeout 900 \
    -o evidence/stb_image/mutants_run_a8b >> "$LOG" 2>&1
  RC=$?; echo "cargo-mutants rc=$RC" >> "$LOG"
  case "$RC" in 0|2|3) ;; *) stop "cargo-mutants exited $RC" ;; esac
  # sanity gate 2 (A8b, 2026-10-20): only-N comparisons are fail-fast noise after a real failure.
  ONLY_LOGS=$(grep -rlE 'only [0-9]+ comparisons' evidence/stb_image/mutants_run_a8b/mutants.out/log/ 2>/dev/null | wc -l)
  BAD_ONLY=0
  while IFS= read -r l; do
    if ! log_has_real_failure "$l"; then
      echo "zero-comparison log without another failure: $l" >> "$LOG"
      BAD_ONLY=$((BAD_ONLY+1))
    fi
  done < <(grep -rlE 'only [0-9]+ comparisons' evidence/stb_image/mutants_run_a8b/mutants.out/log/ 2>/dev/null)
  echo "post-run gate 2: $ONLY_LOGS logs with 'only N comparisons'; $BAD_ONLY without another failure" >> "$LOG"
  [ "$BAD_ONLY" -eq 0 ] || stop "$BAD_ONLY log(s) report only comparisons with no other failure"
  if [ -f evidence/stb_image/mutants_run_a6f/mutants.out/missed.txt ]; then
    A6F_TOTAL=$(grep -c . evidence/stb_image/mutants_run_a6f/mutants.out/missed.txt)
    N=$(comm -12 <(sort evidence/stb_image/mutants_run_a6f/mutants.out/missed.txt) <(sort evidence/stb_image/mutants_run_a8b/mutants.out/caught.txt) | wc -l)
    echo "post-run gate: A6f missed still missed: $((A6F_TOTAL - N))/$A6F_TOTAL" >> "$LOG"
    [ "$N" = 0 ] || echo "REVIEW: $N A6f-missed mutant(s) recorded as caught - expected only if the A6f vectors are in the suite; check before quoting" >> "$LOG"
  fi
  if grep -rq 'compiler unexpectedly panicked' evidence/stb_image/mutants_run_a8b/mutants.out/log/ 2>/dev/null; then stop "rustc ICE present: infrastructure failure, re-test (never unviable)"; fi
  echo "post-run gate: ICE logs: 0" >> "$LOG"
  pass ;;
run6check)
  need_clean; need_lock_on; need_freeze; need_prev run3
  R=evidence/stb_image/mutants_run_a8b/mutants.out
  [ -d "$R/log" ] || stop "missing campaign logs: $R/log"
  for f in caught missed timeout unviable; do [ -f "$R/$f.txt" ] || stop "missing $R/$f.txt"; done
  OUT=evidence/stb_image/a8b_run6check.txt
  [ -e "$OUT" ] && stop "output already exists: $OUT (refusing to overwrite evidence)"
  ONLY_LOGS=$(grep -rlE 'only [0-9]+ comparisons' "$R/log" 2>/dev/null | wc -l)
  BAD_ONLY=0
  while IFS= read -r l; do
    if ! log_has_real_failure "$l"; then
      echo "zero-comparison log without another failure: $l" >> "$LOG"
      BAD_ONLY=$((BAD_ONLY+1))
    fi
  done < <(grep -rlE 'only [0-9]+ comparisons' "$R/log" 2>/dev/null)
  ICE=$(grep -rl 'compiler unexpectedly panicked' "$R/log" 2>/dev/null | wc -l)
  A6F_TOTAL=0; A6F_CAUGHT=0
  if [ -f evidence/stb_image/mutants_run_a6f/mutants.out/missed.txt ]; then
    A6F_TOTAL=$(grep -c . evidence/stb_image/mutants_run_a6f/mutants.out/missed.txt)
    A6F_CAUGHT=$(comm -12 <(sort evidence/stb_image/mutants_run_a6f/mutants.out/missed.txt) <(sort "$R/caught.txt") | wc -l)
  fi
  {
    echo "run6check $(date -Is)"
    echo "campaign: $R"
    echo "logs with only-N comparisons: $ONLY_LOGS"
    echo "only-N without another failure: $BAD_ONLY"
    echo "ICE logs: $ICE"
    echo "A6f missed still missed: $((A6F_TOTAL-A6F_CAUGHT))/$A6F_TOTAL"
    echo "A6f missed recorded as caught: $A6F_CAUGHT"
  } > "$OUT"
  cat "$OUT" >> "$LOG"
  [ "$BAD_ONLY" -eq 0 ] || stop "$BAD_ONLY log(s) report only comparisons with no other failure"
  [ "$ICE" -eq 0 ] || stop "$ICE ICE log(s) present"
  [ "$A6F_CAUGHT" -eq 0 ] || echo "REVIEW: $A6F_CAUGHT A6f-missed mutant(s) recorded as caught" >> "$LOG"
  pass ;;
speed)
  need_clean; need_lock_on; need_freeze; need_prev run6check
  OUT=evidence/stb_image/a8b_speed_r2
  [ -e "$OUT" ] && stop "output already exists: $OUT (refusing to overwrite evidence)"
  mkdir -p "$OUT"
  # bench.sh regenerates the canonical bench.json/bench.log; preserve the before and after copies here.
  for f in bench.json bench.log bench_ext_c.txt bench_ext_shim.txt bench_ext_c2rust.txt bench_summary.json; do
    [ -e "evidence/stb_image/$f" ] && cp -a "evidence/stb_image/$f" "$OUT/$f.before"
  done
  tools/bench.sh stb_image >> "$LOG" 2>&1 || stop "bench failed (see $LOG)"
  [ -s evidence/stb_image/bench.json ] || stop "bench.json missing or empty"
  cp -a evidence/stb_image/bench.json "$OUT/bench.after.json"
  [ -e evidence/stb_image/bench.log ] && cp -a evidence/stb_image/bench.log "$OUT/bench.after.log"
  [ -e evidence/stb_image/bench_summary.json ] && cp -a evidence/stb_image/bench_summary.json "$OUT/bench.after.summary.json"
  SSE_BEFORE=$(ls evidence/stb_image/sse2_magnitude_*.txt 2>/dev/null | wc -l)
  bash tools/sse2_magnitude.sh >> "$LOG" 2>&1 || stop "sse2_magnitude failed (see $LOG)"
  SSE_AFTER=$(ls evidence/stb_image/sse2_magnitude_*.txt 2>/dev/null | wc -l)
  [ "$SSE_AFTER" -gt "$SSE_BEFORE" ] || stop "sse2_magnitude wrote no new report"
  cp -a "$(ls -t evidence/stb_image/sse2_magnitude_*.txt | head -1)" "$OUT/"
  python3 -I tools/jpeg_bench.py --out-dir "$OUT" --json "$OUT/jpeg.json" --table "$OUT/jpeg_table.txt" >> "$LOG" 2>&1 || stop "JPEG benchmark failed (see $LOG)"
  [ -s "$OUT/jpeg.json" ] || stop "JPEG benchmark did not write jpeg.json"
  [ -s "$OUT/jpeg_table.txt" ] || stop "JPEG benchmark did not write jpeg_table.txt"
  echo "speed: PNG bench + SSE2 magnitude + JPEG core/shim vs C NO_SIMD/SSE2 under $OUT" >> "$LOG"
  pass ;;
interop)
  need_clean; need_lock_on; need_freeze; need_prev speed
  OUTDIR=evidence/stb_image/a8b_interop
  [ -e "$OUTDIR" ] && stop "output already exists: $OUTDIR (refusing to overwrite evidence)"
  make workers >> "$LOG" 2>&1 || stop "make workers failed (see $LOG)"
  SHIM=target/fastcheck/libstb_image_shim.a
  [ -f "$SHIM" ] || stop "missing shim library: $SHIM"
  targets/stb_image/interop/interop.sh "$SHIM" "$OUTDIR" >> "$LOG" 2>&1 || stop "interop failed (see $LOG)"
  grep -q 'RESULT: PASS' "$OUTDIR/interop.txt" || stop "interop did not print RESULT: PASS"
  grep -q 'interop: files=' "$OUTDIR/interop.txt" || stop "interop summary missing"
  pass ;;
upstream)
  need_clean; need_lock_on; need_freeze; need_prev interop
  OUTDIR=evidence/stb_image/a8b_upstream_r2
  [ -e "$OUTDIR" ] && stop "output already exists: $OUTDIR (refusing to overwrite evidence)"
  SHIM=target/fastcheck/libstb_image_shim.a
  [ -f "$SHIM" ] || stop "missing shim library: $SHIM"
  targets/stb_image/upstream_tests.sh c "$OUTDIR" >> "$LOG" 2>&1 || stop "upstream C tests failed (see $LOG)"
  targets/stb_image/upstream_tests.sh shim "$OUTDIR" "$SHIM" >> "$LOG" 2>&1 || stop "upstream shim tests failed (see $LOG)"
  python3 - "$OUTDIR" <<'PY' >> "$LOG" 2>&1 || stop "upstream gate failed (see $LOG)"
import pathlib, sys
d = pathlib.Path(sys.argv[1])
def load(name):
    p = d / name
    out = {}
    for line in p.read_text().splitlines():
        parts = line.split("\t")
        if len(parts) >= 3:
            out[(parts[0], parts[1])] = parts[2].strip()
    return out
c = load("upstream_c_cases.tsv")
s = load("upstream_shim_cases.tsv")
translated = {"png", "jpg", "jpeg"}
def fmt(path):
    return path.rsplit(".", 1)[-1].lower() if "." in path else ""
bad, unsupported, c_fail = [], [], []
for key, st in c.items():
    sh = s.get(key, "MISSING")
    if st == "PASS":
        if sh != "PASS":
            ext = fmt(key[1])
            (bad if ext in translated else unsupported).append((key[0], key[1], ext, sh))
    else:
        c_fail.append((key[0], key[1], st, sh))
lines = []
lines.append("upstream gate (BENCHMARK criterion 2)")
lines.append("cases C=%d shim=%d; C pass=%d fail=%d; shim pass=%d fail=%d" % (
    len(c), len(s), sum(v == "PASS" for v in c.values()), sum(v != "PASS" for v in c.values()),
    sum(v == "PASS" for v in s.values()), sum(v != "PASS" for v in s.values())))
lines.append("C-failing cases (not a shim regression): %d" % len(c_fail))
for prog, case, cs, ss in c_fail:
    lines.append("  C-FAIL %s %s (C=%s shim=%s)" % (prog, case, cs, ss))
lines.append("translated C-pass/shim-fail: %d" % len(bad))
for prog, case, ext, ss in bad:
    lines.append("  BAD %s %s (ext=%s shim=%s)" % (prog, case, ext, ss))
lines.append("untranslated C-pass/shim-fail (unsupported): %d" % len(unsupported))
for prog, case, ext, ss in unsupported:
    lines.append("  UNSUPPORTED %s %s (ext=%s shim=%s)" % (prog, case, ext, ss))
text = "\n".join(lines) + "\n"
(d / "upstream_gate.txt").write_text(text)
print(text, end="")
sys.exit(1 if bad else 0)
PY
  pass ;;
threaded)
  need_clean; need_lock_on; need_freeze; need_prev upstream
  OUTDIR=evidence/stb_image/a8b_threaded
  [ -e "$OUTDIR" ] && stop "output already exists: $OUTDIR (refusing to overwrite evidence)"
  SHIM=target/fastcheck/libstb_image_shim.a
  [ -f "$SHIM" ] || stop "missing shim library: $SHIM"
  targets/stb_image/interop/threaded.sh "$SHIM" "$OUTDIR" >> "$LOG" 2>&1 || stop "threaded test failed (see $LOG)"
  grep -q 'RESULT: PASS' "$OUTDIR/threaded.txt" || stop "threaded did not print RESULT: PASS"
  pass ;;
fuzz)
  need_clean; need_lock_on; need_freeze; need_prev threaded
  FZ=targets/stb_image/fuzz
  [ -d "$FZ" ] || stop "missing fuzz dir: $FZ"
  for bin in fuzz_png fuzz_jpeg; do
    [ -e "evidence/stb_image/a8b_$bin.log" ] && stop "output already exists: evidence/stb_image/a8b_$bin.log (refusing to overwrite evidence)"
  done
  for bin in fuzz_png fuzz_jpeg; do
    ( cd "$FZ" && cargo +nightly fuzz build --fuzz-dir . "$bin" ) >> "$LOG" 2>&1 || stop "fuzz build failed for $bin"
  done
  for bin in fuzz_png fuzz_jpeg; do
    case "$bin" in fuzz_png) fam=png;; fuzz_jpeg) fam=jpeg;; esac
    OUTLOG=evidence/stb_image/a8b_$bin.log
    [ -e "$OUTLOG" ] && stop "output already exists: $OUTLOG (refusing to overwrite evidence)"
    WORK=build/stb_image_fuzz/a8b_$bin
    ART=build/stb_image_fuzz_artifacts/a8b_$bin/$(date +%s)
    rm -rf "$WORK"; mkdir -p "$WORK" "$ART"
    python3 -I "$FZ/make_seeds.py" "$fam" "$WORK" >> "$LOG" 2>&1 || stop "seed generation failed for $bin"
    {
      echo "start $(date -Is) minutes=30 bin=$bin"
      echo "rustc: $(rustc +nightly --version 2>&1 || true)"
      echo "cargo-fuzz: $(cargo fuzz --version 2>&1 || true)"
    } > "$OUTLOG"
    ( cd "$FZ" && ASAN_OPTIONS=allocator_may_return_null=1:detect_leaks=0:max_allocation_size_mb=3072:malloc_fill_byte=0:max_malloc_fill_size=2147483648 timeout 2400 cargo +nightly fuzz run --fuzz-dir . "$bin" "$ROOT/$WORK" -- -max_total_time=1800 -timeout=20 -max_len="${FUZZ_MAX_LEN:-4096}" -fork="${FUZZ_FORKS:-2}" -ignore_crashes=1 -artifact_prefix="$ROOT/$ART/" -print_final_stats=1 -rss_limit_mb=6144 ) >> "$OUTLOG" 2>&1
    RC=$?
    echo "end $(date -Is)" >> "$OUTLOG"
    cat "$OUTLOG" >> "$LOG"
    [ "$RC" -eq 0 ] || stop "$bin fuzz exited $RC (crash or timeout; artifacts in $ART)"
    [ -z "$(ls -A "$ART" 2>/dev/null)" ] || stop "$bin produced crash artifacts in $ART"
  done
  pass ;;
fuzzcheck)
  need_clean; need_lock_on; need_freeze; need_prev threaded
  REP=evidence/stb_image/FUZZ_A8B.md
  ART=evidence/stb_image/fuzz_a8b_artifacts
  OUT=evidence/stb_image/a8b_fuzzcheck.txt
  [ -e "$OUT" ] && stop "output already exists: $OUT (refusing to overwrite evidence)"
  [ -f "$REP" ] || stop "missing report: $REP"
  grep -q '^VERDICT: criterion 4 passes on measurement' "$REP" || stop "FUZZ_A8B.md verdict missing or not a pass"
  [ -f "$ART/SHA256SUMS" ] || stop "missing artifact SHA256SUMS: $ART/SHA256SUMS"
  N=$(find "$ART" -maxdepth 1 -type f ! -name SHA256SUMS | wc -l)
  [ "$N" -eq 3 ] || stop "expected 3 artifacts, found $N"
  {
    echo "fuzzcheck $(date -Is)"
    echo "report verdict: criterion 4 passes on measurement"
    echo "artifacts: $N"
    ( cd "$ART" && sha256sum -c SHA256SUMS )
  } > "$OUT" 2>&1 || stop "artifact SHA256SUMS failed (see $OUT)"
  cat "$OUT" >> "$LOG"
  pass ;;
unsafe)
  need_clean; need_lock_on; need_freeze
  OUT=evidence/stb_image/unsafe_map_a8b.json
  [ -e "$OUT" ] && stop "output already exists: $OUT (refusing to overwrite evidence)"
  TMP="$HOME/.cache/verimun-unsafe-scan.json"
  mkdir -p "$HOME/.cache"
  python3 tools/unsafe_map.py targets/stb_image/shim/src > "$TMP" 2>> "$LOG" || stop "unsafe_map.py failed"
  python3 - "$TMP" "$OUT" >> "$LOG" 2>&1 <<'PY' || stop "unsafe map counts differ from 73 / 410 / 0"
import json, sys
items = json.load(open(sys.argv[1]))
d = {"items": items, "blocks": len(items),
     "lines": sum(int(i.get("lines", 0) or 0) for i in items),
     "missing_safety": sum(1 for i in items if i.get("safety") is None and i.get("kind") in ("block", "impl"))}
open(sys.argv[2], "w").write(json.dumps(d, indent=1) + "\n")
print("unsafe map: %d items / %d lines / %d missing SAFETY" % (d["blocks"], d["lines"], d["missing_safety"]))
sys.exit(0 if (d["blocks"], d["lines"], d["missing_safety"]) == (73, 410, 0) else 1)
PY
  echo "unsafe: tools/unsafe_map.py static scan of the shim; not a frozen-path measurement" >> "$LOG"
  pass ;;
lint)
  need_clean; need_lock_on; need_freeze; need_prev fuzzcheck
  OUT=evidence/stb_image/a8b_lint.txt
  [ -e "$OUT" ] && stop "output already exists: $OUT (refusing to overwrite evidence)"
  cargo clippy --workspace --all-targets -q -- -D warnings > "$OUT" 2>&1 || stop "clippy failed (see $OUT)"
  tools/anticheat_selftest.sh >> "$OUT" 2>&1 || stop "anti-cheat self-test failed (see $OUT)"
  grep -q 'SELFTEST PASS' "$OUT" || stop "anti-cheat self-test did not print SELFTEST PASS"
  pass ;;
report_prephaseb)
  need_clean; need_lock_on; need_freeze; need_prev lint
  OUT=evidence/stb_image/a8b_report.txt
  [ -e "$OUT" ] && stop "output already exists: $OUT (refusing to overwrite evidence)"
  python3 -I tools/readme_gen.py > "$OUT" 2>&1 || stop "readme_gen failed (see $OUT)"
  python3 -I tools/report.py --morning >> "$OUT" 2>&1 || stop "report failed (see $OUT)"
  grep -q 'A8 gate: PASS' "$OUT" || stop "report A8 gate is not PASS (see $OUT)"
  [ -s README.md ] || stop "README.md missing"
  [ -s report/index.html ] || stop "report/index.html missing"
  echo "report: commit README.md, MORNING.md and report/index.html before tagcheck" >> "$LOG"
  pass ;;
tagcheck_prephaseb)
  need_clean; need_lock_on; need_freeze
  for step in corpus oom lock run2 run3 crosscheck run6check run2b run3b oomreplayb speedb speed interop upstream threaded fuzzcheck lint report; do
    need_prev "$step"
  done
  OUT=evidence/stb_image/a8b_tagcheck.txt
  [ -e "$OUT" ] && stop "output already exists: $OUT (refusing to overwrite evidence)"
  F="$(cat "$FREEZE")"
  {
    echo "freeze commit: $F"
    echo "HEAD: $(git rev-parse HEAD)"
    git diff --stat "$F" HEAD -- targets/stb_image/core/src targets/stb_image/harness targets/stb_image/oracle verimun-diff Cargo.toml
  } > "$OUT" 2>&1
  D="$(git diff --stat "$F" HEAD -- targets/stb_image/core/src targets/stb_image/harness targets/stb_image/oracle verimun-diff Cargo.toml)"
  [ -z "$D" ] || { echo "$D" >> "$LOG"; stop "frozen paths differ from the freeze commit"; }
  pass ;;
run2b)
  need_clean; need_lock_on; need_freeze; need_prev run6check
  OUT=evidence/stb_image/png_gen1m_a13b.jsonl; [ -e "$OUT" ] && stop "output already exists: $OUT (refusing to overwrite evidence)"
  SB_ORACLE=release_nosimd target/fastcheck/sbdiff gen --subject core --cases 1020000 --seed 7 --label png-1m-a13 --json "$OUT" --quiet || stop "run2b failed to execute"
  [ -s "$OUT" ] || stop "run2b produced no result line"
  python3 -I tools/check_family_min.py "$OUT" --families png --min 1000000 >> "$LOG" 2>&1 || stop "PNG family is below 1,000,000 cases (see $LOG)"
  python3 -I tools/check_family_counts.py "$OUT" --baseline evidence/stb_image/png_gen1m.jsonl --allow png:divergences=-273 --ignore-cases >> "$LOG" 2>&1 || stop "PNG family-count gate failed (see $LOG)"
  stamp_result "$OUT" "SB_ORACLE=release_nosimd"
  pass ;;
run3b)
  need_clean; need_lock_on; need_freeze; need_prev run2b
  OUT=evidence/stb_image/jpeg_gen1m_a13b.jsonl; [ -e "$OUT" ] && stop "output already exists: $OUT (refusing to overwrite evidence)"
  SB_ORACLE=release_nosimd target/fastcheck/sbdiff genjpeg --subject core --cases 1020000 --seed 7 --label jpeg-1m-a13 --json "$OUT" --quiet || stop "run3b failed to execute"
  [ -s "$OUT" ] || stop "run3b produced no result line"
  python3 -I tools/check_family_min.py "$OUT" --families jpeg --min 1000000 >> "$LOG" 2>&1 || stop "JPEG family is below 1,000,000 cases (see $LOG)"
  python3 -I tools/check_family_counts.py "$OUT" --baseline evidence/stb_image/jpeg_gen1m_v01.jsonl --allow jpeg:divergences=-1 --allow jpeg:unsupported=+1 --allow jpeg:compared=-1 --ignore-cases >> "$LOG" 2>&1 || stop "JPEG family-count gate failed (see $LOG)"
  stamp_result "$OUT" "SB_ORACLE=release_nosimd"
  pass ;;
oomreplayb)
  need_clean; need_lock_on; need_freeze; need_prev run3b
  ART=evidence/stb_image/oom/oom-6b0c7bc3; [ -f "$ART" ] || stop "missing OOM artifact: $ART"
  OUT=evidence/stb_image/oom_replay_a13.txt; [ -e "$OUT" ] && stop "output already exists: $OUT (refusing to overwrite evidence)"
  PAYLOAD=evidence/stb_image/oom_replay_a13_payload.bin
  OP=""; REQ=""; FLAGS=""; MODE=""
  read OP REQ FLAGS MODE <<< "$(python3 - "$ART" "$PAYLOAD" <<'PY'
import pathlib, sys
d = pathlib.Path(sys.argv[1]).read_bytes()
if len(d) < 8:
    raise SystemExit("artifact shorter than 8 bytes")
pathlib.Path(sys.argv[2]).write_bytes(d[8:])
print(d[0] % 8, d[1] % 6, d[2] & 7, d[3] & 1)
PY
)"
  [ -n "$OP" ] || stop "could not decode the OOM artifact control header"
  RAW=/tmp/oom_replay_a13.raw
  ( ulimit -v 2097152; SB_ORACLE=releasenosimd timeout 300 target/fastcheck/sbdiff replay "$PAYLOAD" ) > "$RAW" 2>&1 || true
  python3 - "$RAW" "$OUT" "$OP" "$REQ" "$FLAGS" "$MODE" <<'PY' >> "$LOG" 2>&1 || stop "no matching replay line for the decoded request (see $LOG)"
import pathlib, sys
raw, out, op, req, flags, mode = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4]), int(sys.argv[5]), int(sys.argv[6])
names = {0: "load8", 1: "load8", 2: "load8", 3: "load16", 4: "loadf", 5: "info", 6: "is16", 7: "ishdr"}
name = names.get(op, str(op))
flip = "true" if flags & 1 else "false"
m = "mem" if mode == 0 else "cb"
lines = pathlib.Path(raw).read_text(errors="replace").splitlines()
tag = "op=" + name + " req_comp=" + str(req) + " flip=" + flip
idx = next((i for i, l in enumerate(lines) if l.startswith(tag) and ("mode=" + m) in l), None)
if idx is None:
    raise SystemExit("no line starting %r with mode=%s" % (tag, m))
block = lines[idx:idx + 3]
pathlib.Path(out).write_text(
    "artifact: evidence/stb_image/oom/oom-6b0c7bc3\n"
    "decoded: op=%d (%s) req_comp=%d flags=%d mode=%d\n"
    "oracle: SB_ORACLE=releasenosimd; ulimit -v 2097152\n\n" % (op, name, req, flags, mode)
    + "\n".join(block) + "\n")
print("\n".join(block))
PY
  [ -s "$OUT" ] || stop "OOM replay wrote no result"
  stamp_result "$OUT" "SB_ORACLE=releasenosimd op=$OP req_comp=$REQ flags=$FLAGS mode=$MODE"
  pass ;;
speedb)
  need_clean; need_lock_on; need_freeze; need_prev oomreplayb
  OUT=evidence/stb_image/a8b_speed_r3
  [ -e "$OUT" ] && OUT=evidence/stb_image/a8b_speed_r4
  [ -e "$OUT" ] && stop "output already exists: $OUT (refusing to overwrite evidence)"
  mkdir -p "$OUT"
  for f in bench.json bench.log bench_ext_c.txt bench_ext_shim.txt bench_ext_c2rust.txt bench_summary.json; do
    [ -e "evidence/stb_image/$f" ] && cp -a "evidence/stb_image/$f" "$OUT/$f.before"
  done
  tools/bench.sh stb_image >> "$LOG" 2>&1 || stop "PNG bench failed (see $LOG)"
  [ -s evidence/stb_image/bench.json ] || stop "bench.json missing or empty"
  cp -a evidence/stb_image/bench.json "$OUT/bench.after.json"
  [ -e evidence/stb_image/bench.log ] && cp -a evidence/stb_image/bench.log "$OUT/bench.after.log"
  [ -e evidence/stb_image/bench_summary.json ] && cp -a evidence/stb_image/bench_summary.json "$OUT/bench.after.summary.json"
  python3 -I tools/jpeg_bench.py --out-dir "$OUT" --json "$OUT/jpeg.json" --table "$OUT/jpeg_table.txt" >> "$LOG" 2>&1 || stop "JPEG speed benchmark failed (see $LOG)"
  [ -s "$OUT/jpeg.json" ] || stop "JPEG speed benchmark wrote no JSON"
  [ -s "$OUT/jpeg_table.txt" ] || stop "JPEG speed benchmark wrote no table"
  stamp_result "$OUT/jpeg.json" "SB_ORACLE=release_nosimd; JPEG C noSIMD and SSE2; Rust bench profile"
  stamp_result evidence/stb_image/bench.json "SB_ORACLE=release_nosimd; PNG bench profile"
  pass ;;
report)
  need_clean; need_lock_on; need_freeze; need_prev speedb
  OUT=evidence/stb_image/report_$HEADKEY.txt
  python3 -I tools/readme_gen.py > "$OUT" 2>&1 || stop "readme_gen failed (see $OUT)"
  python3 -I tools/report.py --morning >> "$OUT" 2>&1 || stop "report failed (see $OUT)"
  grep -q 'A8 gate: PASS' "$OUT" || stop "report A8 gate is not PASS (see $OUT)"
  [ -s README.md ] || stop "README.md missing"
  [ -s report/index.html ] || stop "report/index.html missing"
  git diff --exit-code -- README.md MORNING.md report/index.html >> "$LOG" 2>&1 || stop "generated files differ from the committed README.md/MORNING.md/report/index.html; commit them"
  echo "report: commit README.md, MORNING.md and report/index.html before tagcheck" >> "$LOG"
  pass_head ;;
tagcheck)
  need_clean; need_lock_on; need_freeze
  need_prev_head report
  need_prev_head trace
  for step in corpus oom lock run2 run3 crosscheck run6check run2b run3b oomreplayb speedb speed interop upstream threaded fuzzcheck unsafe lint report; do
    need_prev "$step"
  done
  git diff --exit-code -- README.md MORNING.md report/index.html > /dev/null 2>&1 || stop "README.md, MORNING.md or report/index.html differ from the committed files; run the report step and commit them"
  OUT=evidence/stb_image/tagcheck_$HEADKEY.txt
  F="$(cat "$FREEZE")"
  PATHS="targets/stb_image/core targets/stb_image/harness targets/stb_image/oracle verimun-diff Cargo.toml Cargo.lock targets/stb_image/shim targets/stb_image/fuzz targets/stb_image/bench targets/stb_image/upstream targets/stb_image/build_worker.sh tools/sse2_magnitude.sh"
  {
    echo "freeze commit: $F"
    echo "HEAD: $(git rev-parse HEAD)"
    git diff --stat "$F" HEAD -- $PATHS
    git diff --stat 535638f HEAD -- tools/jpeg_bench tools/jpeg_bench.py tools/bench.sh
  } > "$OUT" 2>&1
  # The only two exceptions, pinned by blob id.
  for pair in "targets/stb_image/build_worker.sh eb2d6e9081c79faa0128bafe7da71eaa606f85d7" "targets/stb_image/fuzz/Cargo.lock f878ddb16ec8afa7f11fb0f3b756306b9e493dc0"; do
    set -- $pair
    [ "$(git rev-parse "HEAD:$1")" = "$(git rev-parse "$2:$1")" ] || stop "$1 blob differs from its blob at the pinned commit $2"
    echo "$1: blob matches its blob at the pinned commit" >> "$OUT"
  done
  CH="$(git diff --name-only "$F" HEAD -- $PATHS | grep -vx 'targets/stb_image/build_worker.sh' | grep -vx 'targets/stb_image/fuzz/Cargo.lock' || true)"
  TCH="$(git diff --name-only 535638f HEAD -- tools/jpeg_bench tools/jpeg_bench.py tools/bench.sh || true)"
  [ -z "$TCH" ] || { printf '%s\n' "$TCH" >> "$LOG"; stop "bench/speed tools differ from 535638f"; }
  [ -z "$CH" ] || { printf '%s\n' "$CH" >> "$LOG"; stop "measured paths differ from the freeze commit"; }
  cat "$OUT" >> "$LOG"
  pass_head ;;
check)
  need_clean; need_lock_on; need_freeze
  need_prev_head report
  need_prev_head trace
  for step in corpus oom lock run2 run3 crosscheck run6check run2b run3b oomreplayb speedb speed interop upstream threaded fuzzcheck unsafe lint; do
    need_prev "$step"
  done
  OUT=evidence/stb_image/tagcheck_$HEADKEY.txt
  F="$(cat "$FREEZE")"
  PATHS="targets/stb_image/core/src targets/stb_image/harness targets/stb_image/oracle verimun-diff Cargo.toml targets/stb_image/shim targets/stb_image/fuzz targets/stb_image/bench targets/stb_image/upstream targets/stb_image/build_worker.sh tools/sse2_magnitude.sh"
  {
    echo "freeze commit: $F"
    echo "HEAD: $(git rev-parse HEAD)"
    git diff --stat "$F" HEAD -- $PATHS
  } > "$OUT" 2>&1
  CH="$(git diff --name-only "$F" HEAD -- $PATHS | grep -v 'Cargo.lock$' || true)"
  if printf '%s\n' "$CH" | grep -qx 'targets/stb_image/build_worker.sh'; then
    W=build/stb_image/workers/worker_release_nosimd
    if [ -f "$W" ] && [ "$(sha256sum "$W" | cut -d' ' -f1)" = "a69e48664722d42f89899e0803193bac9fb83fe65feadca5aaf09fa365ed505b" ]; then
      echo "build_worker.sh changed after the freeze (parallelism only); release_nosimd worker sha256 matches the evidence" >> "$OUT"
      CH="$(printf '%s\n' "$CH" | grep -vx 'targets/stb_image/build_worker.sh' || true)"
    fi
  fi
  [ -z "$CH" ] || { printf '%s\n' "$CH" >> "$LOG"; stop "measured paths differ from the freeze commit"; }
  cat "$OUT" >> "$LOG"
  pass_head ;;
check)
  need_clean; need_lock_on; need_freeze
  n=0
  if [ -s evidence/stb_image/png_gen1m_a8b.jsonl ]; then
    python3 -I tools/check_family_counts.py evidence/stb_image/png_gen1m_a8b.jsonl --baseline evidence/stb_image/png_gen1m.jsonl --allow png:divergences=-273 >> "$LOG" 2>&1 || stop "run 2 gate fails now (see $LOG)"; n=$((n+1));
  fi
  if [ -s evidence/stb_image/jpeg_gen1m_a8b.jsonl ]; then
    python3 -I tools/check_family_counts.py evidence/stb_image/jpeg_gen1m_a8b.jsonl --baseline evidence/stb_image/jpeg_gen1m_v01.jsonl --allow jpeg:divergences=-1 --allow jpeg:unsupported=+1 --allow jpeg:compared=-1 >> "$LOG" 2>&1 || stop "run 3 gate fails now (see $LOG)"; n=$((n+1));
  fi
  [ "$n" -gt 0 ] || stop "no run2/run3 result files to check"
  pass ;;
*) stop "unknown subcommand '$SUB'; expected oom|corpus|lock|run2|run3|crosscheck|run6|run6check|speed|interop|upstream|threaded|fuzz|fuzzcheck|unsafe|lint|report_prephaseb|tagcheck_prephaseb|run2b|run3b|oomreplayb|speedb|report|tagcheck|trace|check" ;;
esac
