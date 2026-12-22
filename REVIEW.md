# REVIEW.md — Red-team review of M3 mutation campaign (PNG slice)

Independent review by Claude Code (read-only), 2026-10-08 ~06:08, while the campaign was live.

## Verdict
The kill signal is trustworthy; the reported score is not yet (see issues). The differential oracle detects real behaviour changes — every caught mutant failed on a genuine C-vs-Rust divergence or a Rust panic. The baseline gate is logically correct.

## Findings (by severity)

### HIGH
1. **4h timeout truncates the run.** `tools/mutants.sh` wraps cargo-mutants in `timeout 14400`. At ~3 mutants/min, 1807 mutants need ~10h, so the run is cut off at ~35-40% and `mutants_summary.py` still prints a score that looks complete. Fix: raise/remove the timeout, or have the summary compare outcome count vs `mutants.json` and mark the result PARTIAL.

### MEDIUM
2. **Score is diluted by translated-but-never-compared code.** `translated()` skips non-PNG families, but jpeg_info/jpeg_test, all `*_info` functions, psd_is16/pnm_is16 and the `*_test` sniffers are fully translated yet never compared. cargo-mutants mutates all of core (jpeg.rs ~220 mutants, info.rs ~291, formats.rs ~80), so many mutants score "missed" due to harness scope, not test weakness. Fix: compare info/is16/ishdr for all families, or scope (`--exclude`/`--file`) / report per file.
3. **Fail-open paths depend entirely on `compared` floors.** `driver.rs:parallel` swallows thread panics (`h.join().ok()`), and oracle respawn failure silently turns later requests into crashes; only the `compared >= min` floor catches these. Fix: propagate join errors / assert per-thread contribution; add a ceiling on c_crash/c_timeout.
4. **Service restart policy can loop forever and wipe results.** `Restart=on-failure` + `rm -rf $OUT` each cycle = 215+ restarts and result loss on any later failure. Fix: `Restart=no` or StartLimit, timestamped output dirs.
5. **cargo-mutants /tmp copy baseline did not run the harness tests** (only `--package=stb_image-core`). The real-tree gate covers the baseline, but the /tmp copy rebuilds its own workers — a copy-specific breakage would mis-score everything as "caught".

### LOW
6. `c_uninit` suppression can hide a mutant that diverges only on uninit-dependent inputs.
7. No per-case timeout for the in-process Rust core (cargo-mutants 90s timeout is the only guard; fine at -j1).
8. `git diff HEAD` is not minimal: uncommitted M5/JPEG files (fuzz/Cargo.toml, build_worker.sh, tools/fuzz.sh) leak into the cargo-mutants copy. Not referenced by the smoke tests, so PNG results are unaffected, but the run is not exactly reproducible from fe7be80.

## Responses (this session)
- The JPEG "unsupported" revert does NOT hide PNG divergences (comparison is gated on the C oracle's family, not Rust's) — confirmed.
- Applied within scope: fixed the crash-loop (root cause: premature JPEG work), reduced threads 6→4. Committed fe7be80.
- Deferred (need root or a later session): MemoryMax hardening, timeout raise, per-file scoping, join-error propagation. Noted in RESUME.md.

---

# Red team #1 (phase 2, milestone M4) — independent subagent, read-only copy in /tmp/rr

Ran `make interop` itself: PASS (279 PNG files byte-identical, 0 different, 421 unsupported = not translated). `cargo test`: 12/12 pass, also with `--release`. Reproduced A1/A2 numbers from outcomes.json; confirmed the new differential ops compare real upstream statics against the translated code (no shared code), FAIL_FAST is sound, compare() skips no field, core is zero-unsafe, 43/43 ABI symbols.

| # | sev | finding | response |
|---|---|---|---|
| 1 | M | Criterion 5 was re-scoped (A1) after the result was seen; the 81.2 % was measured with a test suite that no longer exists; png/zlib/lib not re-run; MORNING.md headline (40.2 %) is stale. | Accepted. Docs state the re-scope; MORNING.md is rewritten at the end of phase 2 from current evidence. A full PNG-slice re-run with the final suite is NOT done in this phase (open). |
| 2 | M | cargo-mutants baseline only runs `-p stb_image-core` (0.1 s), never the harness tests. | Accepted, not a fix inside cargo-mutants. Mitigated: `tools/mutants.sh` runs the full baseline in the real tree first; I ran the full suite on the unmutated tree before A2 (11/11 pass) and the reviewer re-ran it. Reviewer found caught mutants have real causes (divergences/panics), none only via `min_compared`. |
| 3 | L-M | A2 mutant count fell 390→386 because the F-4 `wrapping_mul` edit removed 4 survivors (convert.rs:141) from the mutant list; they were not killed. A2 was also designed after seeing survivors. | Accepted. **Corrected A2 numbers keeping those 4 as missed:** combined 303/332 = **91.3 %** (T=caught), 301/330 = 91.2 % (excluded), 301/332 = 90.7 % (T=missed). Criteria still met. Recorded as a caveat in MUTATION_REPORT. Also true: part of the A2 gain is non-PNG helper code reached only through `testhooks`, so it measures harness strength on those helpers, not PNG decoding. |
| 4 | M | `tools/verify_anticheat.sh` oracle check looked in a file that no longer contains the include, so it failed falsely, and its `&&/||` precedence was wrong. | **Fixed** (check now looks in `worker_core.h`/`worker.c`, grouped properly). Now PASS. |
| 5 | M | Criterion 3 evidence inconsistent: working-tree `diff_run.jsonl` is from `verify-quick` (99k PNG gen cases) vs 1.19M at HEAD; per-family 1M target met only for PNG. | Accepted; the reviewer's own 3M-case PNG run had 0 divergences. quick-mode numbers must not be compared with full-mode numbers; other families remain unmet by design (not translated). |
| 6 | M | MORNING.md pitch overclaims "drop-in ... millions of inputs": non-PNG loads are "not translated". | Accepted; MORNING.md rewrite will say PNG-only. |
| 7 | M | Fuzzing: 10 min not 30; 3 libFuzzer OOM artifacts untriaged; fuzz oracle changes uncommitted. | **Not fixed**, open. Logged as failure of criterion 4 for now. |
| 8, 9, 10 | L | thread panics swallowed (`join().ok()`), `c_uninit` suppression fail-open, `translated()` hard-coded; FILE mode not used by Core subject. | Item 8: Fixed in p3-t1-redteam (`driver::join_all`, 2 tests). Item 9: Fixed in p3-t1-redteam (exclusion only on pixel bytes where zero- and pattern-init C disagree; all else still compared; see evidence/stb_image/HARNESS_NOTES.md; the Phase 3 note: bytes with no deterministic C value remain unchecked). Item 10: Fixed in p3-t1-redteam (`translated()` derives from `Family::translated`; consistency test). The FILE-mode remark is Not fixed (unchanged). |
| 11 | L | bench JSON hard-codes "panic=abort" which the bench profile does not set. | Open; the claim in bench_summary.json is unverified. |
| 12 | L | Criterion 8 (RLIMIT_AS) has no implementation. | Open; MORNING must list it under not run. |
| 13 | L | HDR conversion tests exclude NaN/Inf/negative colour (C UB there); the (b) "equivalent" labels for clamp mutants rest on reading; capacity-hint class unproven. | Accepted; labels in MUTATION_REPORT are already marked "by reading". |

---

# Red team #3 (2026-10-12)

Independent red-team subagent, read-only. Claims attacked: everything in README.md under "What the evidence says" and "Where 'same as the C' breaks". The findings below are the subagent's report, verbatim.

**Verdict.** The core equivalence result holds up. I re-ran it myself and it reproduced:
- `make interop` gives 683/683 (279 PNG, 404 JPEG).
- A fresh 100k-case JPEG differential at HEAD with a new seed gave 0 divergences.
- 211 real JPEGs from the system (65 progressive), never seen by the project, gave Rust = scalar C = SSE2 C across 8/16-bit, req_comp 0–4 and flip.
- The oracle really is the pinned upstream C. Its blob 9eedabe matches 2c980bb in vendor-src/stb, and nm shows no Rust in any oracle worker. It is not Rust compared to Rust.

What breaks is the framing:
- **Zero-heap condition.** "Same as the C" depends on a zero-filled heap far more than README admits. On about a third of byte-mutated JPEGs, a stock C build returns garbage-dependent pixels. The Rust matches only the calloc build, and README's "where it breaks" section blames only signed overflow.
- **Wrong or overstated statements.** README misstates what happens to untranslated formats, has one wrong number (54 vs 51), and overstates the fuzz result.
- **Mutation scope.** The mutation score covers less than half the core and README doesn't say so.
- **Memory.** The shim uses 2x the C's peak memory on large images.

**Findings**

1. **H – "equivalence is defined against one build (... zero-initialised heap)" / "The C decoder has undefined behaviour on some inputs: signed integer overflow ... about 1.5 %".** The heap condition is the bigger break, and README never explains it.
   - I made 3,200 byte-mutated copies of the 400 generated JPEGs (scratchpad `oom/mut/`).
   - Each one was decoded by the scalar C built with calloc (the stated target), the same C with plain malloc, and the shim. All builds used `-O2 -fwrapv -DSTBI_NO_SIMD`.
   - Plain malloc with `MALLOC_PERTURB_=165` differs from the calloc build on 1,036 of 3,200 files (32 %).
   - Plain malloc without perturbation differs on 197 of the first 200 of those. Most are successful decodes (`ret=1`) whose pixels depend on heap garbage.
   - Stack initialisation has no effect: pattern vs zero stack differed on 0 of 3,200.
   - The Rust equals the calloc build on all 3,200.
   - The harness sees the same thing: `uninit_dep` = 5,162 of 60,910 sampled cases in `evidence/stb_image/jpeg_gen1m.jsonl`, and 328/6,128 in my rerun.
   - The C-side cause is unspecified-value reads, not UB. It isn't classified in `evidence/stb_image/divergences.md`: D-1 covers only PNG/zlib stack reads. `JPEG_STATUS.md:6` says the reason for calloc is "not recorded".
   - BENCHMARK.md:13 pre-registers oracles (a)–(d) with no calloc and no `-fwrapv`. Those were added to `build_worker.sh` in cabd1b9 (2026-10-09 12:13), after the 1M JPEG run, and never amended into BENCHMARK.
   - Fix: add a "C reads uninitialised heap on corrupt JPEGs" item to README's "where it breaks" section with a measured rate, classify it in divergences.md (as a deliberate fix or as C unspecified behaviour), and amend BENCHMARK for the calloc/`-fwrapv` target.

   Response:

2. **H – Scoping of "683 of 683 supported files" (README L9: "Other formats ... still run the original C").** That's false.
   - Re-running interop's 17 "unsupported" files: the shim differs from the C on all 11 BMP/PGM/PPM files. The shim returns `reason=not translated` with NULL. The C decodes them, e.g. `shira_bird8.bmp` → 192x144x3.
   - The source is `core/src/formats.rs:217-219`, which calls `ctx.fail("not translated")`.
   - PROJECT_GUIDE.md:59/639 says this correctly. README L9 and CLAUDE.md L51 say the opposite.
   - Fix: correct README L9 and say "supported = PNG and JPEG only; other formats return NULL".

   Response:

3. **M – Mutation row (93.4 %).** It covers only `png.rs`, `zlib.rs`, `ctx.rs`, `lib.rs` and `convert.rs`: the `--file` list in BENCHMARK.md:63.
   - `jpeg.rs` (1,596 lines), `info.rs` (592) and `formats.rs` (224) were never mutated. That is 2,470 of 4,695 core lines (53 %), and it includes the whole JPEG decoder whose differential results sit in the next row.
   - A1 (BENCHMARK.md:38) narrowed the scope after seeing about 40 % whole-core, and promised a whole-core score "once every format is translated". JPEG is now translated and dispatched, but no JPEG mutation run exists.
   - The raw counts do check out. `outcomes.json` across the 3 shards gives Caught 1025, Missed 73, Timeout 15, Unviable 99. The per-file scores match `mutants_summary_png_a3.json`. There is no core, harness or oracle diff between tag `p3-t1-redteam` (a219e1f) and HEAD.
   - "About nine real" comes from a hand triage. `MUTATION_A3_TRIAGE.md:5` says counts are ±2 and no equivalence was proved by running anything.
   - The survivors `zlib.rs:63` (oversubscribed code lengths accepted), `zlib.rs:184/188` (corrupt symbol returns a symbol instead of an error) and `zlib.rs:264` (the deliberate hang fix) mean the test suite doesn't check corrupt-Huffman error paths.
   - Fix: write "PNG slice only (5 of 8 files)" in the README row, and run A3 on `jpeg.rs`/`info.rs`.

   Response:

4. **M – "libFuzzer: no divergences or crashes in the runs recorded".** The logs contradict it.
   - `fuzz_fuzz_jpeg.log:91` has "deadly signal" (oom/timeout/crash 0/0/1). That was a callback divergence, later excluded by a rule added afterwards.
   - `fuzz_fuzz_jpeg_run2.log` left 1 OOM artifact. `fuzz_summary.json` lists 3 PNG crash artifacts (triaged as OOMs).
   - I replayed the JPEG OOM and slow-unit artifacts from `build/stb_image_fuzz_artifacts/fuzz_jpeg/`. The Rust peak RSS is exactly 2x the C's on all four:

     | artifact | C peak RSS | Rust peak RSS |
     |---|---|---|
     | oom-6b0c… | 1,919 MB | 3,838 MB |
     | slow-unit-305a… | 984 MB | 1,967 MB |
     | slow-unit-faa3… | 721 MB | 1,444 MB |
     | slow-unit-e0fd… | 402 MB | 803 MB |

   - The cause is the shim's `to_malloc` copying the finished `Vec` into a malloc block (`shim/src/lib.rs:317-323`).
   - Pre-registered criterion 4 fails on "OOM-without-C-OOM". Under an RSS-based limit (cgroup), the C succeeds where the shim gets OOM-killed or returns NULL. JPEG_STATUS.md admits Rust vs C peak was never measured.
   - Under `ulimit -v` both behave the same, because virtual reservations are similar.
   - Fix: state per-run crash/OOM counts, report the 2x peak, and either hand the Vec's allocation over without copying or document the difference.

   Response:

5. **M – "975,324 compared, 0 divergences against the scalar C".**
   - The comparison is against the ASan/UBSan `-O1` scalar build with `malloc_fill_byte=0` (`harness/src/oracle.rs`), not the stated `-O2 -fwrapv` target.
   - 14,858 C-abort cases are outside the count. 14,857 were checked separately against `worker_release_nosimd` and all equal, which is good, but README doesn't say so.
   - 975,324 is below the pre-registered ≥1,000,000 (BENCHMARK criterion 3).
   - The run (`jpeg_gen1m.jsonl`, written 01:52) predates commit 9a4db48 (03:38), which changed `jpeg.rs` by 108 lines. The file has no revision field, and `stamp.txt` shows 9a4db48 plus a dirty `build_worker.sh`. So the run can't be tied to a revision, and it isn't known whether `release_nosimd` had `-fwrapv`/calloc at the time.
   - Mitigation: my rerun at HEAD (`sbdiff genjpeg --seed 9001 --cases 100000`) gave 98,125 compared, 0 divergences, 0 panics, and 1,283/1,283 UB cases equal to the plain build.
   - Fix: re-run the 1M at a clean, stamped HEAD and put the oracle build and exclusions in the row.

   Response:

6. **M – Post-hoc exclusion, also behind "0 divergences".**
   - The first 1M run had 4 divergences (`jpeg_gen1m_run1_before_loadf_rule.jsonl`: loadf, callbacks, `src_pos` only). The truncation sweep had 9 before the rule.
   - `compare::is_cb_prefix_quirk` was then added in 9a4db48. It drops 22 cases (9 in truncation) as "unsupported".
   - It decides from the Rust side only (`not_translated(ro)`) and never checks that the C actually took another loader. JPEG_STATUS says "the 1M run saved no repro files", so the attribution was never replayed.
   - The rule isn't in BENCHMARK.md or divergences.md. These are real shim-vs-C behaviour differences.
   - Fix: pre-register the rule, and confirm that the C took another loader by checking the C outcome's family.

   Response:

7. **L – "largest per-channel difference of 255 in 54 of the 56".** Both `sse2_magnitude_{gcc,clang}_*.txt` show 51 files at 255; the others are 253, 250, 247, 62 and 46. The other numbers in that paragraph check out: 56/400, 0 of 4 ordinary files, 13 UB files with 11 in the overlap. Fix: say 51, generated by a script.

   Response:

8. **L – "about 1.5 % of generated JPEGs".**
   - The figure is 14,857/1,000,008 *requests* over generated and mutated inputs; my rerun gives 1.28 %.
   - The next paragraph's file-level figure is 13/400 = 3.25 % of unmutated files.
   - These are different populations and the text doesn't say so. Fix: name the unit.

   Response:

9. **L – "none of the 4 ordinary files" / "700-file corpus".**
   - Of the 4 non-generated JPEGs, `monkey12.jpg` (12-bit) and `testimgari.jpg` (arithmetic) are rejected by stb. Only 2 real JPEGs decode: `testorig` and `testimgint`, both 227x149 baseline.
   - There is no real progressive JPEG in the corpus.
   - 400 of the 700 files live in untracked `build/stb_image/gen_corpus`, created by `tools/fuzz.sh` (`sbdiff writejpegs --seed 77`). If it's missing, `interop.sh` silently runs 300 files and still prints PASS.
   - My 211-system-JPEG check closes the realism gap in practice, but the repo doesn't contain that evidence.

   Response:

10. **L – Interop oracle build.**
    - README says "scalar build, no -fwrapv, no custom allocator", but `interop.sh:13` builds with `clang -O1`, not `-O2`.
    - Byte-identity on the 13 UB files therefore holds for one optimisation level.
    - The plain-malloc interop C passes only because the corpus has almost no corrupt JPEGs (see finding 1).
    - `interop.sh` classifies the 6 `pngsuite/corrupt/x*.png` files as "unknown" and leaves them out of the count. I checked: they match anyway.

    Response:

11. **L – Tested artifact vs shipped artifact.** All differential and interop runs use `profile.fastcheck`, which inherits dev with overflow checks on. `profile.release` has them off, and the shim has no `catch_unwind`. With 0 panics observed this is benign, but the claims are about a debug-arithmetic build.

    Response:

**Claims I tried to break and couldn't**
- The oracle is upstream C, not Rust. The upstream blob matches 2c980bb, nm shows no Rust in the oracle workers, and `make interop`'s nm-check passes.
- Interop reproduces exactly at HEAD: 683/683, 0 different. All rc=0, so no "both crashed, counted same". The regenerated `evidence/stb_image/interop.txt` is identical to the committed one.
- JPEG equivalence to the scalar C reproduces at HEAD with a new seed, including all UB cases against the `-fwrapv`/calloc build.
- The Rust matches the scalar path, and on real JPEGs all three agree: 211 system JPEGs (130 baseline 3-component, 63 progressive 3-component, 7 grey, 2 progressive grey, 1 CMYK) with 0 differences across 8/16-bit, req_comp 0–4 and flip.
- The mutation arithmetic (93.4 / 93.4 / 92.1, per-file scores) matches the raw `outcomes.json` and per-shard txt files. BENCHMARK git history shows A3, A3.1 and A3.2 committed before the run, with no edits to criteria afterwards. I found no test weakening in the `harness/tests` history.
- The generators do reach the claimed features: progressive with refinement and EOB runs, restart intervals, Adobe transforms, 1/3/4 components and all sampling layouts in jpeggen; interlace, 16-bit, CgBI and callback schedules in pnggen and the harness.
- I found no input-sized `vec!` without a `try_vec` probe in `jpeg.rs`. Large-dimension crafted JPEGs return "outofmem"/"too large" the same as the C.

**Paths**
- Repo files: README.md, BENCHMARK.md, targets/stb_image/interop/interop.sh, targets/stb_image/build_worker.sh, targets/stb_image/harness/src/run.rs, targets/stb_image/harness/src/compare.rs, targets/stb_image/shim/src/lib.rs, targets/stb_image/core/src/formats.rs, evidence/stb_image/jpeg_gen1m.jsonl, evidence/stb_image/sse2_magnitude_gcc_20261011_224058.txt, evidence/stb_image/divergences.md, evidence/stb_image/JPEG_STATUS.md, evidence/stb_image/fuzz_fuzz_jpeg.log
- My scratch outputs are under /tmp/claude-1000/-home-l-overnight-rust-2/66563880-e0ea-4107-8bc8-f4fd98da58f2/scratchpad/: the JPEG rerun in `jpeg_9001.jsonl`, the heap-dependence results in `oom/mutres.txt`, and the drivers `oom/hash.c` and `oom/one.c`.

The repo is unchanged by me. `git status` shows only the pre-existing `.claude` changes, and the regenerated `interop.txt` is identical.
