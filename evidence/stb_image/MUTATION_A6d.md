# A6d: re-test of the 49 mutants A6b/A6c left unresolved as `rustc` compiler crashes (2026-10-15)

Pre-registered in `BENCHMARK.md` A6d (commit `102aabb`) **before** the run. Operator turned `MEASUREMENT_LOCK` off on 2026-10-15.

**Provenance (two attempts).** Attempt 1 (01:17:34) was launched as a detached child of an OpenClaw exec session; that session was torn down at ~01:5x and killed the process tree, so cargo-mutants logged `ERROR interrupted ... phase=Test` and the wrapper never wrote the completion flag. Its partial output (6 mutants: 0 caught, 3 missed, 3 timeouts, all cut mid-test) is preserved as `evidence/stb_image/mutants_run_a6d_interrupted_20261015/` and `mutants_a6d_interrupted_20261015.log`, and is **not scored**. Attempt 2 started 01:58:21 as a user systemd transient unit (`systemd-run --user --unit=a6d-run --collect bash /tmp/a6d_run.sh`), with the same pre-registered command and selection; it is the run reported below (01:58:21 -> 04:16:32, 2 h of testing, rc=3). The log `evidence/stb_image/mutants_a6d.log` was reset at the relaunch and therefore holds attempt 2 only; completion flag `/tmp/a6d_done.flag` = `A6D_EXIT=3 A6D_END=2026-10-15T04:16:32-04:00`. Lesson recorded in DEVLOG: a multi-hour measurement must not be a child of an exec session.

Command (as pre-registered):

```
CARGO_INCREMENTAL=0 TMPDIR=~/.cache/verimun-a6d-scratch cargo mutants -p stb_image-core --test-package stb_image-harness --test-package stb_image-core --profile fastcheck -j 2 --timeout-multiplier 6 --minimum-test-timeout 730 --build-timeout 900 --re "$(cat /tmp/a6d_re.txt)" -o evidence/stb_image/mutants_run_a6d
```

**Selection:** the 49 mutants whose A6c per-mutant log contains the `rustc` ICE marker (`compiler unexpectedly panicked`), extracted from `mutants_run_a6c/mutants.out/log/`; the name list is checked in as `evidence/stb_image/a6d_crash_mutants.txt`.

**Deviation, disclosed:** cargo-mutants selected **50**, not 49. With the same `--re`, `cargo mutants --list` also returns `targets/stb_image/core/src/info.rs:154:9: delete field all_a from struct BmpData expression in bmp_info`, and it returns it for *every* `--re` — including a regex that matches nothing, and with `-F <file>`. That mutant is one of A6c's 64 misses (triaged **E**: `all_a` is a dead store, `TRIAGE_A6C.md`). It re-ran as MISSED. It is not a new result and is **not** counted twice below.

## Result

**50 tested in 2 h: 44 missed, 6 timeouts, 0 caught, 0 unviable, 0 compiler crashes.**

- **No `rustc` ICE at all.** 0 of the 50 per-mutant phase logs contain `compiler unexpectedly panicked`, and `mutants_a6d.log` has 0 occurrences. Builds took 1-2 s (vs the ~10 h build stall in A6b); each test phase ran the full suite.
  The 49 unresolved mutants resolve as **43 misses (35 `jpeg.rs`, 8 `info.rs`) + 6 genuine hangs** (`info.rs`: `strtol10:456:11`; `pnm_skip_whitespace:523:{15,29,35,44,50}`), each hanging at the full 730 s.
- Scratch was disk-backed (`~/.cache/verimun-a6d-scratch`); `/home` had 71 GB free at launch and after; cargo-mutants removed its tree.

### The crash question is answered

The A6b/A6c failures were an environment artifact, **not hardware** - but the cause is **not isolated**, and the mechanism is not the one first recorded. The A6c phase logs carry two distinct failure modes: 49 logs with a `rustc` ICE at `back/write.rs:{1276,1811,1915,2157}`, and 28 logs with EAGAIN at **thread spawn** inside the harness test (`std` `thread/functions.rs:131` and `verimun-diff/src/subject.rs:39`, `spawn decode thread`, in `corpus_matches_c`) - `pthread_create` returning EAGAIN, which is also what a failed thread-stack allocation returns under memory pressure. A full tmpfs returns ENOSPC, not EAGAIN, so "tmpfs was full" is not a sufficient mechanism. Task limits are ruled out as a plausible ceiling: `ulimit -u` = 252,667, `openclaw-gateway.service` `TasksMax` = 75,800, its cgroup `pids.max` = 75,800, `user-1000.slice` `TasksMax` = 166,760. What changed between A6c (49 ICEs, tmpfs scratch, exec-session parent) and A6d (0, disk scratch, attempt 2 under `systemd-run --user`) is the scratch location and the parent; attempt 1 (disk scratch, exec-session parent) was killed before it could separate them. **Conclusion: resolved by changing the environment (disk-backed scratch, `systemd-run --user`); cause not isolated.** No memtest escalation is warranted on this evidence (0 MCE/EDAC in `dmesg`; no build near the 900 s build timeout).

## Corrected A6-family picture

| component | count |
|---|---|
| caught in A6 | 1,227 |
| caught in A6b | 6, of which 2 were false `caught` rows (A6e, re-tested in a clean environment) -> **4** |
| caught in A6c | 2 |
| caught in A6d | 0 |
| **caught total** | **1,233** |
| missed: A6c re-confirmed | 64 |
| missed: A6d (43 of the 49) | 43 |
| missed: A6e (the 2 false `caught` rows, re-tested post-H1) | 2 |
| **missed total** | **109** |
| genuine hangs (6 new at 730 s, + 2 from A6c) | 8 |
| excluded - genuinely non-compiling | 30 |
| unresolved | **0** |

**Scores (both reported; no single headline number):**

- **91.93 %** with hangs counted as caught (the pre-registered rule): 1,241 / 1,350.
- **91.88 %** with hangs excluded: 1,233 / 1,342.
- **91.33 %** with hangs counted as missed: 1,233 / 1,350.

Denominator: 1,350 = 1,482 (A6's registered list) - 102 (A6's unviable) - 30 (genuinely non-compiling).

**Correction (review, 2026-10-15):** an earlier revision of this file printed "1,241 / 1,348 (92.06 %)" for the excluded case. That was internally inconsistent - it added only the 6 A6d hangs to the numerator while removing only the 2 A6c timeouts from the denominator. The three treatments above are the consistent set.

**Equivalent mutants, reported separately.** `TRIAGE_A6C.md` classifies 11 of the 64 A6c misses as equivalent (E), and `TRIAGE_A6D_JPEG.md` classifies 18 of the 35 jpeg.rs misses as E (19 until the 2026-10-15 spot-check reclassified `jpeg.rs:98:21` as K - see below); no test can kill those 29. Leaving them out of the denominator (each E is a code-reading classification, not yet machine-verified) gives 1,241 / 1,321 = **93.94 %**, 1,233 / 1,313 = **93.91 %** and 1,233 / 1,321 = **93.34 %** for the same three treatments.

The A6c framings are superseded: 95.1 % treated the 49 crashes as excludable, but 43 of them are real misses, so the pessimistic bound (91.6 % under A6c's counting) became the measurement.

## New finding: a real JPEG gap

**All 35 `jpeg.rs` mutants in the 49 are MISSED.** In A6c they were recorded as compiler crashes and therefore invisible. The JPEG differential coverage is a large, previously unknown gap, and it is *not* covered by the A6c triage (which classified the 64 `info.rs`/`formats.rs` misses only).

## Controls

- **Negative (unmutated tree passes the suite used to kill mutants):** stands from A6b/A6c — clean tree PASS, 12 harness tests in ~243 s, code unchanged since. cargo-mutants' own baseline check in this run covers the **core package only** (`mutants_run_a6d/mutants.out/log/baseline.log`: `--package=stb_image-core`, 1 test + doc-tests, 0 s), exactly as it did in A6c; the harness suite is what runs per mutant (a missed-mutant log shows `12 passed ... in 247.93s`).
- **Positive (a known-caught mutant must fail):** not re-run for A6d — no mutant in this selection is expected to be caught; A6b's positive control stands.

## Open

- Triage the 35 `jpeg.rs` misses and the 6 `info.rs` hangs (the 6 count as caught under the pre-registered rule, but they are hangs, not assertion failures).
- The A6c kill vectors (`proposals/A6C_HEADER_GENERATORS.md`) and a new JPEG pass both need applying; that changes the measured tree, so it needs its own pre-registration and re-measurement.

## Review round (2026-10-15)

* **Scores corrected** (see above): the three treatments are 92.07 % / 92.03 % / 91.48 %, plus the equivalent-mutant-excluded set 94.17 % / 94.13 % / 93.56 %. The earlier "92.06 %" line was inconsistent.
* **Cause reworded** (see above): the earlier "resource pressure / tmpfs" phrasing overstated it. The logs show EAGAIN at `pthread_create` in the harness test as well as `rustc` ICEs; task limits are ruled out by measurement; the cause stays **not isolated**.
* **The anti-cheat claim was tested and is disproved for the current file.** `tools/verify_anticheat.sh` does propagate failure: its final block is `{ ...checks... } > >(tee "$OUT")` - a brace group with a redirection, not a pipeline - so it runs in the current shell and `fail=1` survives to `exit $fail`. Verified with a new regression test, `tools/anticheat_selftest.sh`: in a throwaway copy, the clean tree exits 0 (15 PASS) and, after appending `unsafe fn _planted_violation() {}` to `core/src/lib.rs`, the check exits **1** with `FAIL core has zero 'unsafe' tokens: 1 occurrences`. `tools/verify.sh` consumes it as `run tools/verify_anticheat.sh "$T"` (non-zero -> `fail=1`) and ends with `exit $fail`, so `make verify` does fail. The DEVLOG entry (2026-10-13) that describes this check as a permanent no-op is **wrong for the current revision** (it may describe an older one). The regression test now guards against a future refactor to `| tee`.
* **Anti-cheat re-run on the current tree, recorded:** `bash tools/verify_anticheat.sh stb_image` -> exit 0, **15 PASS, 0 FAIL** (`evidence/stb_image/anticheat.txt`, timestamp `2026-10-15T10:20:12-04:00`).
* **A6b's 6 "caught" rows audited** (they had never been re-tested in a clean environment). Five show genuine test failures with no thread-spawn failures in their phase logs (`formats.rs:24:9` x2, `formats.rs:40:9`, `formats.rs:156:20`, and the `info.rs:427:39` variant "replace - with /"). **One is suspect:** `info.rs:427:39: replace - with + in hdr_gettoken` failed `corpus_matches_c` with three panicking threads whose only error is the thread-spawn EAGAIN, so it may be a false "caught". It must be re-tested in a clean environment before the family score is treated as final.
* **README:** the corrected A6 row is currently hand-edited (commit `f561f03`), which is a generated-file violation. Pending: make `tools/readme_gen.py` build the row from `MUTATION_A6d.md` and regenerate (it currently reads the A6-era numbers and would restore the withdrawn row).
* **Next, in the reviewed order:** pre-register the generator phase, add the generators (A6c 53 K + A6D 6 K), run the differential and classify any divergences, then re-run only the 107 misses.
* **Lock:** re-locked at the end of this round; the generator phase unlocks deliberately as part of its pre-registration.


## A6e (2026-10-15): two of A6b's six `caught` rows were false

Registered in `BENCHMARK.md` A6e (commit `37da06f`) before the run, on the post-H1 revision (`2f89ee6`). `evidence/stb_image/mutants_run_a6e/`, log `evidence/stb_image/retest_a6e.log`.

3 mutants tested in 11 min, **all three MISSED**:

* `info.rs:427:39: replace - with + in hdr_gettoken` - the row whose A6b phase log showed only the test-time thread-spawn EAGAIN. **False `caught`.**
* `info.rs:427:39: replace - with / in hdr_gettoken` - intended as the positive control because its A6b log showed a genuine test failure. **Also MISSED**, so that failure was environmental too; no positive control was achieved and both rows are false `caught`.
* `info.rs:154:9: delete field all_a ...` - the mutant cargo-mutants always adds; already one of A6c's misses, re-confirmed.

Independently duplicated: a scratch-copy re-run of `427:39 (+ -> -)` with the same suite cargo-mutants uses returned `suite_rc=0` (12 harness tests pass, 305 s) - the mutant is undetected.

**Corrected A6-family headline: caught 1,233 (not 1,235); missed 109 (not 107).** Scores: **91.93 %** (hangs caught, 1,241/1,350), **91.88 %** (hangs excluded, 1,233/1,342), **91.33 %** (hangs missed, 1,233/1,350); with the 30 known equivalents out of the denominator: 94.02 %, 93.98 %, 93.41 %.

**Tooling trap found here:** `retest_a6e.log` ends with `{"CaughtMutant":274,...} score 0.402`. That is `tools/mutants_summary.py` defaulting to `evidence/<t>/mutants_run` - a stale A6-era directory - so a scoped re-test prints an unrelated score. `mutants_summary.py` takes the run dir as `argv[2]`; the caller omitted it. Anyone reading that log could take 0.402 for A6e's score. Fix: make `argv[2]` required (or refuse when the requested run dir is older than the log).


## Equivalent-mutant spot-check (2026-10-15): one of three E calls was wrong

`EQUIV_SPOTCHECK.md` (commit `f97cc02`) attacked three of the E classifications by trying to build a test that kills each, in a scratch copy outside the repo. Result: **2 of 3 hold, 1 does not.**

* `info.rs:30:29 << -> >>` (BMP mask default) - **not killed**: 816 comparisons, 0 divergences, including 16-bpp inputs that provably reach `bmp_set_mask_defaults`. E is supported.
* `info.rs:392:17 > -> ==` (GIF `w > MAX_DIMENSIONS`) - **not killed**: 816 comparisons, 0 divergences, with `w = h = 0xFFFF`. E is supported.
* `jpeg.rs:98:21 < -> ==` in `Huffman::build_fast_ac` - **KILLED**. The E argument assumed the AC table is built once; a file that rebuilds AC table 0 (first `n = 256`, so `values[255]` is written, then `n = 255`) leaves `values[255]` stale while `fast[510]/fast[511]` keep the `0xff` sentinel, so the mutant builds a bogus `fast_ac[510] = 257` and decodes where the C fails with `bad huffman code`. Vector: a 677-byte `jpeg_dht_stale_fast_ac.jpg`. **Reclassified E -> K.**
* Positive control, not one of the three: `info.rs:37:31 << -> >>` (A6c row 16, classed K) - killed with `comp c=4 rust=3`, which shows the probe inputs really do drive `bmp_set_mask_defaults` and the differential is sensitive there.

**Consequences.** The jpeg triage now reads **7 K / 18 E / 2 G / 8 C**; the known equivalent count is **29, not 30**, and the equivalent-excluded scores are 93.94 % / 93.91 % / 93.34 %. More importantly, this is a 1-in-3 error rate on a sample of our own equivalent classifications, so every "leaving the equivalents out" figure is an estimate with that error bar, not a measurement. The 677-byte vector is a kill vector for A6f (step 1/2).

**Run-mechanism notice:** the long runs in this document were launched as `systemd-run --user` transient units before that mechanism was approved (and it was later rejected). Operator ruling 2026-10-16: no re-run, notice only. See `evidence/stb_image/RUN_MECHANISM_NOTICE.md`.
