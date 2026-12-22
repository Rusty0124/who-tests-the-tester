# A8 runbook — exact commands, for an operator launching from tmux

Companion to `BENCHMARK.md` amendment **A8** (revised 2026-10-16, still **PROPOSED**). The operator launches every long run in `tmux`; nothing here uses a daemon, a unit or a scheduler.

```
tmux new -s verimun
cd ~/overnight-rust-2-clone
```

## Step 0 — the verify-quick "stall": CLOSED 2026-10-17 (measured, no harness change)

**What the evidence already says.** `targets/stb_image/verify_target.sh --quick` runs two truncation sweeps with a 3-hour budget each (`timeout 10800`), and the core sweep measured **3754.2 s (62.6 min)** for 5,579 cases (`evidence/stb_image/diff_run.jsonl`, the `trunc`/`Core` line). The 2026-10-15 silence started right after the shim block's first `ok`, which is exactly where the **shim** truncation sweep begins. So the leading explanation is not a hang: `make verify-quick` is a **~2-2.5 h pipeline**, and its own 90-minute wrapper timeout killed it.

**Confirm it, in the foreground:**

```bash
script -q -c 'time make verify-quick' /tmp/vq-$(date +%Y%m%d-%H%M).log
```

**Result, 2026-10-17:** the shim sweep takes **3,636 s wall against ~200 s CPU** - 2.6M compared, 0 divergences, 0 Rust panics, 5,571 C crashes all `ub_crash_rust_equals_plain_scalar_build`, i.e. ~0.65 s per crash, consistent with a worker respawn after each UBSan abort. The "stall" is closed: it was this sweep doing its job. **The respawn cost is investigated after the freeze; no harness change is made for it now.** Do not re-run the sweep to re-confirm it - the numbers above are the measurement.

To time the suspect step alone (~1 h), without the rest of the pipeline:

```bash
D=target/fastcheck/sbdiff; TH=12; SEED=$(date +%s)
time $D trunc --subject shim --threads "$TH" --pattern-every 0 --seed "$SEED" --label shim --json /tmp/trunc-shim.jsonl --quiet
```

## Step 1 — the JPEG OOM replay (A8 run 1)


**Prerequisite, and it is real:** there is no single-input replay path in `sbdiff` today - `corpus` walks a directory and the corpus manifest check forbids extra files. Add `--file <path>` to `sbdiff` (one input, the same op set the corpus command uses) **before** the freeze commit; it is a harness change, so it belongs before the revision is recorded.

```bash
ART=evidence/stb_image/oom/oom-6b0c7bc3
sha256sum "$ART"   # 4e7236f9370897c71620178dfdee3ca93ea9db4c6ca49ff216ef1b7cedbe1d20
# 2 GiB for the Rust side and the C worker alike (the fuzz run's default RSS limit)
( ulimit -v 2097152
  target/fastcheck/sbdiff file --file "$ART" --subject core --label oom-replay --json /tmp/oom.jsonl )
```

Decision rule: **if the C worker also fails to allocate, criterion 4 passes on measurement**; **if the C survives and Rust fails, it is a Rust defect** - fix it, re-verify, and only then continue to run 2. Record the exact `ulimit` value and both outcomes either way.

## Record the frozen revision and lock, before run 2

```bash
git rev-parse HEAD | tee /tmp/freeze-commit
bash tools/a8.sh corpus                 # writes evidence/stb_image/gen_corpus_jpeg_a8b.sha256 (400 files)
bash tools/a8.sh oom                    # writes evidence/stb_image/oom_replay_a8b.jsonl
git add evidence/stb_image/gen_corpus_jpeg_a8b.sha256 evidence/stb_image/oom_replay_a8b.jsonl
git commit -m 'A8b: record the freeze corpus and OOM replay'
bash tools/a8.sh lock                  # verifies the committed corpus evidence, then locks oracle + verimun-diff
tools/measurement_lock.sh status        # check: base: <sha> equals /tmp/freeze-commit; oracle and verimun-diff are listed
```

At tag time, the frozen paths must be identical to that commit:

```bash
git diff --stat "$(cat /tmp/freeze-commit)" v0.1-evidence -- \
  targets/stb_image/core targets/stb_image/harness targets/stb_image/oracle verimun-diff Cargo.toml
# must print nothing; anything else voids the freeze
```

## Run 2 — PNG differential to 1,000,000 generated cases

```bash
D=target/fastcheck/sbdiff; EVD=evidence/stb_image
SB_ORACLE=release_nosimd time $D gen --subject core --cases 1000000 --seed 7 --label png-1m --json $EVD/png_gen1m.jsonl --quiet
# cross-check only (sanitized default), reported separately, never silently reconciled:
time $D gen --subject core --cases 1000000 --seed 7 --label png-1m-asan --json $EVD/png_gen1m_asan.jsonl --quiet
```
Cite the freeze-start number as: **99,138 compared** (`diff_run.jsonl`, `gen`/`png`), which the report's criterion row reports as **104,130 = 99,138 + 4,992 zlib-API**, with 859,225 truncation prefixes separately.

## Run 3 — JPEG differential to 1,000,000 generated cases

```bash
SB_ORACLE=release_nosimd time $D genjpeg --subject core --cases 1000000 --seed 7 --label jpeg-1m --json $EVD/jpeg_gen1m_v01.jsonl --quiet
```
Expect 0 divergences against the `-O2 -fwrapv -DSTBI_NO_SIMD` reference; the A4 run of this size took 251 s.

## Run 4 — speed

```bash
time tools/bench.sh stb_image        # PNG re-measured; writes evidence/stb_image/bench*.json
time tools/sse2_magnitude.sh         # scalar vs SSE2 divergence count for the caveat
```
JPEG speed has never been measured - report it even if unflattering.

## Run 5 — interop (stated reference), upstream tests, threads, fuzz, clippy, anti-cheat

**First change the reference:** `targets/stb_image/interop/interop.sh` must build the `-O2 -fwrapv -DSTBI_NO_SIMD` variant, not the `-O1` scalar one. Commit that before run 5.

```bash
make workers && make upstream-tests && make threaded && make interop
tools/fuzz.sh stb_image png 1800 && tools/fuzz.sh stb_image jpeg 1800
cargo clippy --workspace --all-targets -q -- -D warnings && cargo fmt --all -- --check
tools/anticheat_selftest.sh && tools/check_corpus.sh
```

## Run 6 — full-core mutation (the long one)

```bash
mkdir -p ~/.cache/verimun-a8-scratch
TMPDIR=~/.cache/verimun-a8-scratch CARGO_INCREMENTAL=0 time cargo mutants -p stb_image-core \
  --test-package stb_image-harness --test-package stb_image-core --profile fastcheck \
  -j 2 --timeout-multiplier 6 --minimum-test-timeout 730 --build-timeout 900 \
  -o evidence/stb_image/mutants_run_a8b 2>&1 | tee evidence/stb_image/mutants_a8b.log
```
~2,700 mutants, 10-14 h at `-j 2`. A `rustc` panic is an infrastructure failure and is re-tested, never counted unviable. Then triage survivors as A6c/A6D/A6F did.

## Run 7 — regenerate, audit, tag

```bash
python3 -I tools/readme_gen.py && python3 -I tools/report.py --morning
tools/check_corpus.sh && tools/anticheat_selftest.sh
# evidence-auditor + red-team passes over every published sentence, then:
git tag -a v0.1-evidence -m 'v0.1 evidence freeze' && git push newrepo v0.1-evidence
```
Gate: every computed section CURRENT at the tag, 0 auditor mismatches. A divergence **or a crash** in any run stops the freeze - classify, fix or record, publish if it is a finding.
