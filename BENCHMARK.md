# BENCHMARK.md — pre-registration (written 2026-10-07 00:08, before any Rust was written)

Target: `stb_image.h` v2.30, upstream commit `2c980bb59875b0d32144a71867fbdebb2f77cd20` (`targets/stb_image/upstream/UPSTREAM_SHA`).
License: dual MIT / public domain (Unlicense) — read from `targets/stb_image/upstream/LICENSE` (lines "ALTERNATIVE A - MIT License", "ALTERNATIVE B - Public Domain").
PngSuite corpus: own permissive license in `upstream/tests/pngsuite/PngSuite.LICENSE`. libjpeg-turbo test images: license in `corpus/libjpeg-turbo-testimages/LICENSE.md` (IJG + BSD-3 for the code; images are test data from that project — see SOURCE.txt, upstream commit 3a0fd7c).

## Scope (pre-registered)
* **Default configuration only**: no `STBI_NO_*`, no `STBI_ONLY_*`, default `STBI_MAX_DIMENSIONS` (1<<24), default malloc, SSE2 enabled on x86-64, `STBI_ASSERT` = `assert` (asserts ACTIVE; the oracle is compiled without `-DNDEBUG`).
* `stb_image_write.h` is not translated (used only as a C test-image generator).
* Not translated / not exported: `stbi_convert_wchar_to_utf8` (Windows-only, `#ifdef _WIN32 && STBI_WINDOWS_UTF8`), `STBI_NO_*` variants, `STBI_NEON` path, `STBI_FAILURE_USERMSG`.
* ABI checklist: the 43 `T` symbols of the default C object: `evidence/stb_image/abi_inventory.txt`.
* Format families (the unit for "per family" criteria): **png** (incl. zlib inflate + `stbi_zlib_*`), **jpeg**, **gif**, **bmp+tga**, **psd+hdr+pic+pnm** ("misc"). Shared infrastructure (input, flip, conversion) is exercised by all.
* Oracles: (a) default C = `-O2` SSE2, (b) `-DSTBI_NO_SIMD` scalar, (c) default + ASan/UBSan (`-O1 -g -fsanitize=address,undefined`) used by all differential testing; (d) ASan+NO_SIMD.

## Criteria (each: how measured → what counts as failure)
| # | Criterion | Measurement | Failure |
|---|---|---|---|
| 1 | **Core: zero unsafe** | `tools/verify_anticheat.sh`: `#![forbid(unsafe_code)]`, grep for `unsafe` tokens, no deps, no build.rs, no extern/#[link]/#[no_mangle], no `#[path]`/`include!` | any hit |
| 1b | **Shim: unsafe inventory** | `tools/unsafe_map.py` counts unsafe blocks/fns/lines; every block has `// SAFETY:` | missing SAFETY; (count is reported, not gated) |
| 2 | **Upstream tests** | `targets/stb_image/upstream_tests.sh {c,shim}`: png_regress rows (ref_results.csv), image_test per-file, stbi_read_fuzzer per-file; cases that pass on C must pass on shim. Programs needing internals reported as "internal"; zero-case programs count 0. | any case passing on C but failing on shim, once the format is translated; "not translated" formats are reported as *unsupported*, never pass |
| 3 | **Differential** | ≥ 1,000,000 generated/mutated cases per format family reached (M1–M7) + 100% of corpus files under every combination (req_comp 0..4 × {8-bit,16-bit,float,info,is_hdr,is_16bit} × flip{0,1} × input{mem,callbacks}) + truncation at every offset of small files; compared against ASan/UBSan C in forked oracle workers. Fields: ret/NULL, w, h, channels-in-file, every pixel byte, failure_reason string, info/is_* results, bytes consumed from callbacks. | any unexplained divergence |
| 4 | **Fuzzing** | cargo-fuzz (libFuzzer) differential target per family, ≥ 30 min wall time per family (families run concurrently, equal wall time), executions reported per target | any divergence, crash, panic, OOM-without-C-OOM |
| 5 | **Harness strength** | `cargo mutants` on the core, test-package = harness; baseline run on the unmutated tree must pass first (abort otherwise); built with debug info; score ≥ 80% (caught/(caught+missed)); report both with timeouts counted as caught and excluded; list every survivor | score < 80% |
| 6 | **Performance** | criterion/own timing: median ratio Rust-core / C over a fixed corpus, both `-O2`-equivalent (`opt-level=3`, `lto="fat"`, `codegen-units=1`, native CPU NOT used on either; C `-O2`, no LTO needed since single TU); PNG vs default C; JPEG vs `STBI_NO_SIMD` C (pass/fail) and vs SSE2 C (reported). "Faster than C" is never claimed unless flags are at parity. | median ratio > 1.5 |
| 7 | **vs c2rust** | c2rust 0.22.1 transpile of the same default config: unsafe fn / unsafe lines / raw-pointer uses / clippy warnings / LOC / test pass rate / speed | (reported, not gated) |
| 8 | **Hostile input** | forked-oracle workers survive sanitizer aborts; Rust never panics/aborts/over-allocates (RLIMIT_AS) | any Rust panic or abort |
| 9 | **Concurrency** | N threads with different thread-local flip/unpremultiply/iphone settings and per-thread failure reasons vs per-thread C runs; no cross-thread failure-reason leak | any mismatch |
| 10 | **Interop** | `make interop`: independent C program from upstream header only, built against C and against the shim; `nm` shows Rust symbols and no C decoder in the shim build; byte-for-byte identical output files on every corpus file | any byte difference on a translated format |

## SIMD pre-registration (rule 10)
Measure SSE2-C vs scalar-C bit-identity over the whole corpus + generated JPEGs. If identical → Rust must match both. If not → Rust matches scalar; every SSE2 difference documented as "implementation-defined in C" with counts. `std::arch` is forbidden in the core (unsafe); speed cost reported.

## Known deliberate-fix candidates (pre-registered expectation)
* C `assert()` failures (abort) → Rust returns an error (deliberate fix).
* Sanitizer-detected UB in C (signed overflow, OOB read) → Rust returns defined behavior; classified in `evidence/stb_image/divergences.md`.

## Amendments
* **A1 (2026-10-08, M3):** scoped the mutation target from "the whole core" to the PNG-slice files (`png.rs`, `zlib.rs`, `ctx.rs`, `lib.rs`, `convert.rs`) via `cargo mutants --file`. Reason: at M3 only PNG is translated and differentially tested, so mutants in the not-yet-translated code (`info.rs` format sniffers, `jpeg.rs`, `formats.rs`) score "missed" purely from harness scope (never exercised), not test weakness — mixing them into the M3 number understates harness strength (observed whole-core ~40% with `info.rs` at 17% and `jpeg.rs` at 0%, while `lib.rs` was 95%). The whole-core score remains the M8 target, once every format is translated.
* **Audit note (2026-10-12):** the figures in the A1 rationale above (~40 % whole-core, `info.rs` 17 %, `jpeg.rs` 0 %, `lib.rs` 95 %) come from the invalid crash-loop run: a partial run (831 of 1,807 mutants; `mutants_run/mutants.out/outcomes.json` start_time 2026-10-08 06:01 −04:00, no end time) started just before fix `fe7be80` (06:04), which is the commit that fixed the crash loop. `mutants_summary.json` and `mutants_run/` are untracked (git-ignored via `.git/info/exclude`), so a reader cannot reproduce these figures from the repository. They are not used for any score. A1 itself is unchanged (pre-registration). (B1 wording added 2026-10-13, AUDIT_2026-10-12c.md.)
* **A1 result (recorded 2026-10-08, see `evidence/stb_image/MUTATION_REPORT.md`):** PNG-slice run (cargo-mutants 27.1.0): 862 caught / 210 missed / 45 timeout / 99 unviable (1216). Score 81.2 % (timeouts as caught), 80.4 % (excluded), 77.2 % (timeouts as missed). The pre-registered ≥ 80 % target (criterion 5) is **met narrowly** on the two treatments the criterion names; per-file it is not: convert.rs ≈ 51 %, ctx.rs ≈ 61–64 %. This is a PNG-slice score, not the whole-core score (M8).
* **A2 (2026-10-08, M3, registered BEFORE the re-run):** re-run mutation testing on the two weakest files only, after the Task C test additions (internal-function differentials against the C `static` helpers, all-family header queries, boundary-dimension PNGs, zlib stored/fixed block alignment, exact-fit buffers).
  * Scope: `convert.rs` + `ctx.rs` of `stb_image-core` (`cargo mutants --list` at registration time: **386** mutants; the earlier 390 was the pre-change count, `convert.rs` changed by one `wrapping_mul` fix F-4). No mutant is excluded, no `#[mutants::skip]`, no config file.
  * Command (single invocation, new output directory): `timeout 14400 cargo mutants -p stb_image-core --test-package stb_image-harness --test-package stb_image-core --profile fastcheck -j 2 --timeout-multiplier 6 --minimum-test-timeout 90 --file targets/stb_image/core/src/convert.rs --file targets/stb_image/core/src/ctx.rs -o evidence/stb_image/mutants_run_convert_ctx`.
  * Deviation from NEXT.md's `-j 4`, stated up front: one run of the new test suite peaks at ~6.8 GB RSS (measured by sampling `/proc`, workers + test binary); four concurrent runs could need ~27 GB on a 30 GB machine that also runs other software, so `-j 2` is used (the cap in NEXT.md is "at most 4"). If the run exceeds 2 hours I stop it and report the partial result.
  * Baseline for comparison (A1 run, timeouts counted as caught): convert.rs 51.4 %, ctx.rs 64.0 %, the two combined 55.7 % (185/332).
  * Success criteria (chosen now): combined (convert+ctx) ≥ 85 % **and** each file ≥ 75 %, timeouts counted as caught; the other two treatments (timeouts excluded / counted as missed) are reported next to it, together with every surviving mutant. Mutants judged equivalent in `MISSED_TRIAGE.md` stay in the denominator.
  * The result will be reported whether or not the criteria are met.
  * **A2 note (added before the successful run, same day):** the first launch of the command above (output dir `evidence/stb_image/mutants_run_convert_ctx`, 4 mutants done, all timeouts) was aborted by me after 15 min: a mutant that breaks every case made the test suite save a repro file and spawn a pattern worker per divergence, so each such mutant burned the whole 90 s timeout. I added a fail-fast switch to the cargo tests (`sbh::run::FAIL_FAST`: after the first divergence or Rust panic the remaining cases are skipped; the test still fails, so detection is unchanged), committed it, and re-launched with the identical command and the NEW output directory `evidence/stb_image/mutants_run_convert_ctx_v2`. The aborted partial run is kept untouched and is not used for any score.
  * **A2 result (recorded):** convert.rs 89.7 %, ctx.rs 97.4 %, combined **92.4 %** (T=caught; 92.3 % excluded; 91.8 % T=missed), 386 mutants: 301 caught / 25 missed / 2 timeout / 58 unviable. Criteria (combined ≥ 85 %, each file ≥ 75 %) **met**. Before: 51.4 % / 64.0 % / 55.7 %. Details and the 25 survivors: `evidence/stb_image/MUTATION_REPORT.md`. The png/zlib/lib scores are still the A1 numbers; no merged PNG-slice number is claimed.
  * **A2 correction (red team #1):** counting the four `convert.rs:141` survivors that disappeared when F-4 changed the expression, A2 is 91.3 % / 91.2 % / 90.7 %, not 92.4 / 92.3 / 91.8. Criteria still met. See REVIEW.md.

* **A3 (2026-10-10, Phase 3, registered by the operator BEFORE the run):** a fresh mutation run of the PNG slice with the final test suite. A3 replaces A1 as the PNG-slice number, because A1 was measured with a test suite that no longer exists.
  * **Scope:** the five A1 files of `stb_image-core`: `png.rs`, `zlib.rs`, `ctx.rs`, `lib.rs` and `convert.rs`. No mutant is excluded. There is no `#[mutants::skip]` and no mutants config file.
  * **Suite:** the harness at the commit tagged `p3-t1-redteam` (NEXT2.md, task T1). Tests, harness and core do not change from that commit until every A3 invocation has ended.
  * **Values the agent records here before the first invocation** (in an addendum, committed before that invocation):
    * the suite commit hash
    * the `cargo mutants --list` count for the five files
    * T, the wall time of one full run, on the unmutated tree, of the test command cargo-mutants runs for each mutant
    * B, the time of one incremental rebuild
    * M, the minimum per-mutant timeout: max(90 s, 3 × T), rounded up to a multiple of 10 s. This replaces A2's 90 s, so that a normal full test run can never be scored as a timeout.
    * E, the estimated run time: count × (T + B) ÷ 2
    * N, the shard count: 1 if E ≤ 7 h, otherwise ceil(E ÷ 7 h)
  * **Command:** the same flags and FAIL_FAST setting as A2, with M as the minimum timeout:
    `timeout 28800 cargo mutants -p stb_image-core --test-package stb_image-harness --test-package stb_image-core --profile fastcheck -j 2 --timeout-multiplier 6 --minimum-test-timeout M --file targets/stb_image/core/src/png.rs --file targets/stb_image/core/src/zlib.rs --file targets/stb_image/core/src/ctx.rs --file targets/stb_image/core/src/lib.rs --file targets/stb_image/core/src/convert.rs -o evidence/stb_image/mutants_run_png_a3`
  * **If N > 1:** add `--shard k/N`, using round-robin sharding if this cargo-mutants version supports it. Each shard goes in the output directory `evidence/stb_image/mutants_run_png_a3_s<k>of<N>`, one shard per night, all on the same suite commit. If N > 6, no shard is started until the operator decides.
  * **Criterion (as criterion 5):** ≥ 80 % on both treatments criterion 5 names: timeouts counted as caught, and timeouts excluded. Unviable mutants are excluded from every denominator. The score with timeouts counted as missed, the per-file scores and every surviving mutant are reported next to it, but not gated.
  * **When the score counts:** the A3 score is computed only once every shard has finished. Until then, the result is reported as PARTIAL with the number of mutants completed. The same applies to an invocation cut off by its timeout.
  * **Mutant count:** if the run's mutant count differs from the registered `--list` count, every difference is explained, and missing mutants count as missed.
  * **Reporting:** the result is reported whether or not the criterion is met.

* **A3.1 (2026-10-10, registered by the operator BEFORE any A3 invocation; no A3 data exists yet):** two procedural changes to A3, both because the machine now has 64 GB of RAM. The criterion, scope, suite and reporting rules of A3 are unchanged.
  * **Workers:** `-j 4` instead of `-j 2`, so E = count × (T + B) ÷ 4. The shard rule (N = 1 if E ≤ 7 h, otherwise ceil(E ÷ 7 h); no shard started if N > 6) is unchanged.
  * **Hardware check per shard:** before and after every shard, the full unmutated suite (the T measurement command) is run once. If either run fails, crashes or takes more than 1.5 × T, that shard's result is discarded and reported as INVALID (possible hardware or environment fault), and the shard is rerun on a later night. Available RAM must be at least 32 GB when a shard starts.

* **A3.2 (2026-10-10, registered by the operator BEFORE any A3 invocation; no A3 data exists yet):** one procedural change to A3 and A3.1, to save calendar time. The criterion, scope, suite, command, shard count formula, timeout and reporting rules are unchanged.
  * **Shards run back to back.** A3 and A3.1 say one shard per night. Instead, all N shards run one after another in a single supervised shell script (`tools/a3_shards.sh`). Each shard still has its own output directory, its own `timeout 28800` and its own `--shard k/N`.
  * **Baselines.** The A3.1 check (the full unmutated suite passes and takes at most 1.5 × T) runs before shard 0, between every pair of shards, and after the last shard. A single run between shards k and k+1 counts as both "after k" and "before k+1". If a baseline fails, the shard before it is INVALID and no later shard starts.
  * **Resume.** After a failure or interruption, the script is rerun with the same arguments. It skips shards already recorded VALID in `evidence/stb_image/a3_shards_status.log` and reruns any other shard in a fresh output directory. An INVALID shard's directory is kept and not used for any score.
  * **Everything else in A3.1 applies**: `-j 4`, at least 32 GB available RAM when a shard starts, and no more than 4 workers.
  * **A3 addendum (2026-10-10, Phase 3c PREPARE, recorded BEFORE any A3 invocation):**
    * Suite commit: `a219e1f6ece097eaa6a8c4a8ab06e0332aaaf063` (tag `p3-t1-redteam`). No change to `core/src` or the harness since that commit.
    * `cargo mutants --list` count for the five files: **1212**.
    * T = **243 s** (`cargo test --profile fastcheck -p stb_image-harness -p stb_image-core -q`, unmutated tree, passed, `real 4m2.6s`).
    * B = **1 s** (3 incremental rebuilds after `touch targets/stb_image/core/src/png.rs`, `cargo test --no-run`: 0.22 s each; rounded up to 1 s).
    * M = max(90, 3 × 243 = 729) rounded up to a multiple of 10 = **730 s**.
    * E = 1212 × (243 + 1) ÷ 4 = 73,932 s = **20.5 h**.
    * N = ceil(20.5 h ÷ 7 h) = **3**. Sharding: `--shard k/3` (round-robin if supported), run back to back by `tools/a3_shards.sh 3 730 243` (A3.2); output directories `evidence/stb_image/mutants_run_png_a3_s<k>of3`.
    * Section-0 facts at measurement: git clean, no leftover jobs, 43 GB RAM available, 85 GB disk free.

  * **A3 result (2026-10-11, all 3 shards VALID, recorded): criterion MET.** 1212 mutants (= registered count 1212, none missing): 1025 caught / 73 missed / 15 timeout / 99 unviable. Score **93.4 %** (timeouts caught), **93.4 %** (timeouts excluded), 92.1 % (timeouts missed, not gated). Per file: convert.rs 89.7 %, ctx.rs 97.4 %, lib.rs 97.4 %, png.rs 93.8 %, zlib.rs 93.5 %. Baselines (before/after each shard) 245-255 s, limit 364 s. All 73 survivors and the per-shard table: `evidence/stb_image/MUTATION_REPORT_A3.md`.

* **A4 (2026-10-12, registered BEFORE the rerun):** a fresh 1,000,000-case JPEG differential rerun against the stated equivalence target, in the clone `~/overnight-rust-2-clone`.
  * **Equivalence target (binding, per CLAUDE.md):** the Rust core must match the C built with `-O2 -fwrapv -DSTBI_NO_SIMD` and a zero-initialised heap. The oracle is the existing `worker_release_nosimd` variant, built by `targets/stb_image/build_worker.sh:27` as `clang -O2 -fwrapv -DSTBI_NO_SIMD -DSTBI_MALLOC(sz)=calloc(1,(sz))` (zero-initialised heap); the harness selects it with `SB_ORACLE=release_nosimd`. Its compile line is recorded in the evidence file.
  * **Command:** `sbdiff genjpeg --cases 1000000 --seed 777 --threads 4 --label jpeg_gen1m_a4 --json evidence/stb_image/jpeg_gen1m_a4.jsonl`.
  * **Quirk rule:** a case whose small callback read makes the C sniffer take an earlier, untranslated loader (`cb_prefix_took_untranslated_loader`) is counted in the run total but excluded from the compared set and reported as its own counter. The rule is applied identically to both sides; no other case is excluded.
  * **Recorded before the run:** the suite commit hash, the worker build command and flags, the case count and the seed.
  * **Reporting:** the result is reported whether or not it passes; any unexplained divergence is a failure. The existing `evidence/stb_image/jpeg_gen1m.jsonl` (2026-10-09) is kept unchanged; the new run writes a new dated file.
* **A5 (2026-10-12, registered BEFORE the rerun):** for the A4 rerun only, when `SB_ORACLE=release_nosimd`, the scalar cross-check worker used as the JPEG reference is the `-O2 -fwrapv -DSTBI_NO_SIMD` build (`worker_release_nosimd`) instead of the ASan/UBSan scalar build (`worker_nosimd_asan`).
  * **Reason:** A4 states the equivalence target as the fwrapv build, but the harness routed any input on which the sanitized scalar build aborts (signed-overflow UB in the IDCT, about 1.5 % of generated JPEGs) into the `?` crash bucket and excluded it from `compared`. With the fwrapv reference those inputs do not abort and are compared.
  * **Consequence, accepted:** in this mode the ASan scalar cross-check does not run, so `jpeg_c_scalar_crash_where_sse2_ok` and the UB counters are zero for the A4 run. UB counts remain documented from the earlier ASan run (`jpeg_gen1m.jsonl`).
  * **No other behaviour changes:** with `SB_ORACLE` unset or `nosimd`, the harness still uses `worker_nosimd_asan`, so all existing evidence is unaffected.
  * **Quirk rule and equivalence target remain as A4.**
* **A6 (2026-10-13, registered BEFORE the run):** mutation-test the three files A3 left out - the JPEG decoder and the format sniffers - with the same harness and treatments A3 used.
  * **Scope:** `targets/stb_image/core/src/jpeg.rs`, `targets/stb_image/core/src/info.rs`, `targets/stb_image/core/src/formats.rs`. No mutant is excluded; no `#[mutants::skip]`; no mutants config file.
  * **Registered count:** 1,482 mutants, from `cargo mutants --list` saved as `evidence/stb_image/mutants_list_a6.txt` (formats.rs 80, info.rs 291, jpeg.rs 1,111).
  * **Command:** `cargo mutants -p stb_image-core --test-package stb_image-harness --test-package stb_image-core --profile fastcheck -j 4 --timeout-multiplier 6 --minimum-test-timeout 90 --file targets/stb_image/core/src/jpeg.rs --file targets/stb_image/core/src/formats.rs --file targets/stb_image/core/src/info.rs -o evidence/stb_image/mutants_run_a6`.
  * **Baseline:** the unmutated suite passed before the run (12 harness tests, 257 s, `rc=0`).
  * **Treatments:** score with timeouts counted as caught (the gated treatment), plus timeouts excluded and timeouts counted as missed, as A3.
  * **Criterion:** ≥ 80 % on the gated treatment (criterion 5); per-file scores reported.
  * **Reporting:** reported whether or not it passes; survivors listed for triage.
## cJSON (second target)

**Pre-registered 2026-10-13, before any translation (tag `cjson-prereg`).**

- **Upstream:** DaveGamble/cJSON, commit `c859b25da02955fef659d658b8f324b5cde87be3` (`v1.7.19`), MIT (`targets/cjson/upstream/LICENSE`). Contribution policy: no `CONTRIBUTING.md` (404) and no AI clause found in `README.md`; recorded for the operator.
- **Scope:** `cJSON.c` (parse, print, DOM) behind a C-ABI shim. `cJSON_Utils.c` is out of scope until the first family is complete.
- **Default configuration only:** no `CJSON_*` customisation macros; default `CJSON_NESTING_LIMIT`; default float parsing.
- **Equivalence build:** `clang -O2 -g` default cJSON (single reference; cJSON has no SIMD paths). Differential runs also cross-check under ASan/UBSan.
- **Format families (unit for the per-family criteria):** `json` (parse + DOM) and `print` (serialize).

**Criteria (PROMPT.md rule 16), per family:**

| # | Criterion | Measurement | Failure |
|---|---|---|---|
| 1 | Core zero unsafe | `tools/verify_anticheat.sh cjson`: `#![forbid(unsafe_code)]`, no deps, no build.rs | any hit |
| 1b | Shim unsafe inventory | `tools/unsafe_map.py`; every block carries `// SAFETY:` | missing SAFETY |
| 2 | Upstream tests | cJSON's own suite on C vs shim; a case passing on C must pass on shim | any pass-on-C/fail-on-shim |
| 3 | Differential | >= 1,000,000 generated/mutated JSON inputs per family + 100% of corpus files under every API/setting combination; compare return value, DOM shape, error offset and printed bytes | any unexplained divergence |
| 4 | Fuzzing | cargo-fuzz differential target per family, >= 30 min each, time split evenly, executions reported | any divergence/crash/panic |
| 5 | Harness strength | cargo-mutants on the core; baseline must pass first; >= 80% | <80% or failing baseline |
| 6 | Performance | median parse/print within 1.5x of C, per family | >1.5x |
| 7 | Hostile input | forked-oracle workers survive sanitizer aborts; Rust never panics/aborts | any Rust panic |
| 8 | Concurrency | N threads with independent DOMs vs per-thread C | any mismatch |
| 9 | Interop | independent C program from upstream `cJSON.h` only, against C and shim; byte-identical on every corpus file | any byte difference |

**Amendments:** as stb_image - committed before the run they govern; pre-registered criteria are never edited after results.

### Pipeline reuse, measured (2026-10-13, step 2d; result, not a criterion)

Numbers are copied from `evidence/cjson/reuse_2026-10-13.txt` (`python3 -I tools/target_reuse.py cjson`, scaffold at `a1229e6`) and `evidence/cjson/reuse_stb_baseline_2026-10-13.txt` (`python3 -I tools/verimun_diff_reuse.py`). Lines are non-blank lines; glue lines use `verimun_diff_reuse.py`'s metric (non-blank, not a pure `//` comment) and its module set.

| What | Files | Lines |
|---|---|---|
| Shared pipeline run unchanged (`verimun-diff/src` + `Cargo.toml`, `tools/verify.sh`, `verify_anticheat.sh`, `summarize.py`, `unsafe_map.py`); `git diff cjson-prereg` empty | 17 | 1,296 |
| `targets/cjson` files byte-identical to the stb_image file (`harness/src/rng.rs`, `oracle/worker.c`) | 2 | 14 |
| `targets/cjson` files copied from an stb_image file and edited | 26 | 1,181 (587 of them inside difflib matching blocks; an upper bound, since it includes lines like `}`) |
| `targets/cjson` files with no stb_image counterpart (`harness/src/gen.rs`) | 1 | 216 |

**Plug-in glue vs the generic engine:** the cJSON plug-in glue is **404** code lines (`compare.rs 65, corpus.rs 33, lib.rs 10, oracle.rs 32, plugin.rs 80, protocol.rs 108, rng.rs 1, run.rs 75`; `compare.rs` includes its unit-test module). It runs on the **1,000** generic `verimun-diff/src` lines with no change to them. The stb_image baseline from the same script is 1,000 generic vs **601** glue.

**Does this support the "reusable engine" claim?** Partly. For the differential engine, yes: a second, unrelated C library (JSON parser/printer, not an image decoder) plugged in with zero changes to `verimun-diff`. Its glue is 404 lines, smaller than stb_image's 601 and less than half the 1,000 generic lines it reuses. It ran 130,206 cases end to end (`evidence/cjson/diff_run.jsonl`). The evidence is weaker than it looks:
1. **Nothing is translated.** The subject adapter (34 lines) and the generators (216 + 109) are scaffold size. `protocol.rs` and `run.rs` will grow once the Rust side has to produce the DOM dump. Measure again after the first family.
2. **The shim side has never run.** `abi_check.sh`, `interop/` and the shim differential are scaffolded but reported NOT RUN; `upstream_tests.sh` and the threaded check are not scaffolded. Their reuse is unmeasured.
3. **Target-level scripts are reused by copy-and-edit, not shared:** 26 of 29 files were modified and only 2 are byte-identical.
4. **Not every shared tool is target-generic.** `tools/verify_anticheat.sh` hard-codes `#include "stb_image.h"` in its oracle check (cJSON FAILs it), and `tools/report.py` is stb_image-only (not counted above). Both need operator changes before a second target is a first-class citizen (DEVLOG, cJSON scaffold).

* **Audit note (2026-10-13; AUDIT_2026-10-12c.md B10, AUDIT_2026-10-12.md):** the figures below sit in pre-registered text (A2/A3) and are unchanged; each has no evidence file checked in, so it is **disclosed here** rather than left silent.
  - **A2 scope - registered `--list` count 386:** no saved `--list` output. The 386 *run* total is verified from `mutants_run_convert_ctx_v2/mutants.out/outcomes.json`. A3's registered **1212** is now backed by `evidence/stb_image/mutants_list_a3_20261013.txt`; the A1-era "earlier 390" remains unbacked.
  - **A2 deviation - ~6.8 GB RSS peak:** measured by sampling `/proc`; no sampling log is checked in.
  - **A3 addendum - T = 243 s and B = 1 s:** no measurement log; the values appear only as inputs in `a3_shards_status.log` and `A3_RUN_PARAMS.txt`.
  - **A3 addendum - 43 GB RAM / 85 GB disk free:** no `free`/`df` output is checked in.
  - **A2 correction - the four `convert.rs:141` survivors:** the arithmetic checks out, but the four mutants come from a pre-F-4 listing that is not saved.

* **A6b (2026-10-13, registered BEFORE the re-run):** re-test only the 153 A6 mutants that were recorded as TIMEOUT, with a per-mutant timeout above the full suite time.
  * **Timeout:** `M = max(90 s, 3 x T) = 730 s`, with `T = 242.9 s` from `evidence/stb_image/t_measurement_20261013.log` (2026-10-13). A3 used the same rule and saw 15 timeouts; A6 used the bare 90 s floor, which made `missed = 0` impossible and is why this re-run exists (see `evidence/stb_image/REDTEAM_A6.md`).
  * **Scope:** the 153 names in `evidence/stb_image/mutants_run_a6/mutants.out/timeout.txt`, selected with `cargo mutants --re` (an alternation of the exact `--list` names). No other mutant is re-run; the 1,227 caught stay as they are.
  * **Command:** `cargo mutants -p stb_image-core --test-package stb_image-harness --test-package stb_image-core --profile fastcheck -j 4 --timeout-multiplier 6 --minimum-test-timeout 730 --re "$(cat /tmp/a6b_re.txt)" -o evidence/stb_image/mutants_run_a6b`
  * **Reporting:** all three scores (timeouts caught / excluded / missed) are reported and **no single headline number** is claimed. Any mutant that comes back MISSED is a real test gap and goes to `triage-survivor`; any mutant still timing out at 730 s is a genuine hang, a stronger basis for counting timeouts as caught than a 90 s cutoff.
  * **A6 and its correction stay as they are.** New write-up: `evidence/stb_image/MUTATION_A6b.md`.

* **A6c (2026-10-14, registered BEFORE the re-run):** re-test the **145** mutants A6b left unresolved - the 86 recorded unviable, the 58 missed, plus `targets/stb_image/core/src/info.rs:429:19: delete ! in hdr_gettoken`, whose **build** hung ~10 h. Selected with `cargo mutants --re` (alternation of the exact names; scratch file `/tmp/a6c_re.txt`).
  * **Fix for the A6b failure mode:** `CARGO_INCREMENTAL=0`, `-j 2`, and a **build timeout** `--build-timeout 900` - the stall was a build, not a test. Scratch tree copied without `target/` (no stale Rust artifacts).
  * **Compiler crashes are infrastructure failures:** a `rustc` ICE is recorded as *infrastructure failure, re-test*, and **never** as unviable. ICEs must not shrink the denominator (A6b had 79 of them).
  * **Test timeout:** `M = max(90 s, 3 x T) = 730 s` (T = 242.9 s, `evidence/stb_image/t_measurement_20261013.log`), `--timeout-multiplier 6`.
  * **Controls first:** unmutated tree must pass (negative), a known-caught mutant must fail (positive). A6b's 5-mutant spot-check passed both controls and found all 5 to be real misses.
  * **Command:** `CARGO_INCREMENTAL=0 cargo mutants -p stb_image-core --test-package stb_image-harness --test-package stb_image-core --profile fastcheck -j 2 --timeout-multiplier 6 --minimum-test-timeout 730 --build-timeout 900 --re "$(cat /tmp/a6c_re.txt)" -o evidence/stb_image/mutants_run_a6c`
  * **Reporting:** all three scores, no single headline number. New write-up `evidence/stb_image/MUTATION_A6c.md`; A6, A6b and their corrections stay as they are.
  * **Resource facts (see DEVLOG, A6b post-mortem):** zero OOM kills; `/home` 83 GB free; `/tmp` is **tmpfs (31 GB)** and the per-mutant workspace build is the suspected starvation vector - monitor it during the run.

* **A6d (2026-10-14, registered BEFORE the re-run):** re-test the **49** mutants whose A6b/A6c failures were `rustc` compiler crashes (EAGAIN in codegen), with the resource pressure removed.
  * **Scratch on disk, not tmpfs:** run with `TMPDIR=~/.cache/verimun-a6d-scratch` (a cache path; `/tmp` is tmpfs) so cargo-mutants' per-job tree and its target dir are disk-backed.
  * **Parallelism:** `-j 2`, `CARGO_INCREMENTAL=0`, `--build-timeout 900`, `--timeout-multiplier 6`, `--minimum-test-timeout 730` (M = 730 s, T = 242.9 s).
  * **Selection:** the 49 mutants flagged as compiler crashes. The 30 genuinely non-compiling stay excluded; the 2 timeouts stay counted as caught (they hung at the full 730 s).
  * **If a compiler crash recurs:** it is logged as *infrastructure failure*, never as unviable, and reported as unresolved. A recurrence after disk-backed scratch + `-j 2` is the point at which to escalate to hardware checks (memtest86+, XMP off, temperatures under load).
  * **Reporting:** all three scores, no single headline. New write-up `evidence/stb_image/MUTATION_A6d.md`.

* **H1 (2026-10-15, registered BEFORE the change):** remove the harness's per-case thread leak.
  * **What is wrong.** `verimun-diff/src/subject.rs::with_time_limit` runs one case on a fresh thread with a 16 MiB stack and, on timeout, **leaks that thread by design** ("the stuck thread is leaked (it cannot be killed safely)"). The limit is used only for JPEG-starting inputs: `targets/stb_image/harness/src/subject.rs` calls `with_time_limit(CASE_TIME_LIMIT_SECS, 16 << 20, ..)` with `CASE_TIME_LIMIT_SECS = 20`. A leaked thread keeps running, so it also burns CPU, which slows later cases and leaks more threads. Full write-up: `evidence/stb_image/ENV_FAILURE_INVESTIGATION_20261015.md`.
  * **Change (chosen, simplest):** on the **first** case timeout the runner stops the run instead of carrying on: it prints a single unambiguous `CASE_TIMEOUT` marker (family + a short case description) to stderr and terminates the test process with a distinct exit code. No thread is abandoned, so no cascade can build; the run still registers as a detection, which is the existing treatment for a hang.
  * **Alternative considered, not chosen now:** run each time-limited decode in a subprocess worker, the way the C oracle side already works. It is the more faithful fix, but it is a larger change and is registered here as the follow-up if the simple fix proves insufficient.
  * **Test-only slow-case hook (needed for verification):** probe v2 showed the harness cannot be made slow from outside (see `ENV_FAILURE_INVESTIGATION_20261015.md` section 6 - no per-case timeout ever fired), so the change adds a harness-level hook: `SB_CASE_SLEEP_SECS=<n>` makes every time-limited (JPEG) case sleep `n` seconds before running. Unset by default and never set during a measurement; it exists so that "the timeout path fired" can be demonstrated, and it is reusable as the control for any later timeout question.
  * **Verification:** (a) the harness build plus its own tests pass; (b) with `SB_CASE_SLEEP_SECS=30` and the 20 s limit, the first case ends the process with the `CASE_TIMEOUT` marker and exit code 87 - the process exits instead of accumulating threads; (c) `make verify-quick` unchanged on the unmutated tree.
  * **Provenance:** the leaky path (the per-case time limit that leaks its thread) landed in `fe0452c` and is therefore present in every run since it; **whether any run hit it is unknown** - no per-case timeout has ever been observed to fire in this harness (probe v2, negative). "Which runs paid for it" is not a claim this evidence supports.
  * **Two different failures, kept separate:** (i) the `rustc` ICEs happen while compiling, in a separate process, before any test runs - a test-thread leak cannot cause them directly and at most adds CPU load to concurrent builds; (ii) the `failed to spawn thread` (EAGAIN) errors happen at test time, after the build - only this second class is within the leak's causal reach.
  * **Measured-tree rule:** this change alters the harness, so it must not be folded into any existing measurement. Runs after it are a new revision, and the evidence-staleness rules apply as usual.


* **A6e (2026-10-15, registered BEFORE the run):** re-test the one A6b `caught` row whose phase log shows only the test-time thread-spawn EAGAIN (`targets/stb_image/core/src/info.rs:427:39: replace - with + in hdr_gettoken`), with its sibling `replace - with /` as the positive control (that one shows a genuine detection). Question: does the 1,235 caught total include a false `caught`?
  * **Settings (as A6d):** `TMPDIR=~/.cache/verimun-a6e-scratch` (disk-backed), `-j 2`, `CARGO_INCREMENTAL=0`, `--build-timeout 900`, `--timeout-multiplier 6`, `M = 730 s`.
  * **Revision:** this runs on the **post-H1** harness (`2f89ee6`), so it is a new revision; the pre-H1 A6-family results stand as they are, labelled.
  * **Outcomes:** a row that comes back MISSED in a clean environment was a false `caught` (the caught total drops and every score moves); a row that comes back CAUGHT confirms A6b's record.
  * **Reporting:** a short note in `evidence/stb_image/`; `MUTATION_A6d.md` unchanged unless a false `caught` is confirmed.


* **A6f (2026-10-15, registered BEFORE the change):** apply the triage's kill vectors and generators, prove them on the differential, then re-measure only the surviving mutants.
  * **Why:** the A6c triage (`TRIAGE_A6C.md`, 53 class-K rows) and the JPEG triage (`TRIAGE_A6D_JPEG.md`, 6 class-K rows) name input classes the harness never generates, and the A6-family survivors are concentrated there. The A6-family headline is now **1,233 caught / 109 missed** (`MUTATION_A6d.md`, corrected by A6e) - not the withdrawn 1,235.
  * **Revision:** the harness changed at H1 (`2f89ee6`: end the run on the first per-case timeout). This amendment builds on H1. A6-A6e results stand as they are, labelled with the harness revision that produced them.
  * **Step 1 - fixed vectors (deterministic, ~540 requests):** port `evidence/stb_image/proposals/a6c_vectors.py` to `internal::header_fixed_vectors()` and run every vector through `{OP_INFO, OP_IS16, OP_ISHDR} x {MODE_MEM, MODE_CB (empty schedule), MODE_CB [1], MODE_CB [7]}` as a new test `header_fixed_vectors_match_c`. Every vector's C outcome is already executed (`proposals/a6c_vectors_c_oracle.txt`); the unmutated Rust agrees on all 45 (`proposals/a6c_vectors_rust_unmutated.txt`), so this step is a control as well as a killer.
  * **Step 2 - structured generators:** Part B of `proposals/A6C_HEADER_GENERATORS.md` (structured BMP/PIC/TGA/HDR branches; it raises `rng.below(8)` to `rng.below(12)`, so **existing seeds produce different streams** - recorded here) plus the JPEG set G-A..G-E of `proposals/A6D_JPEG_GENERATORS.md`. G-A (full-resolution JPEG prefix sweep) is capped at a small-corpus subset if the step-1 sweep is too expensive in the mutation profile. **Out of scope:** G-F (the 2 GB guard band) and G-G.
  * **Step 3 - differential run before any re-scoring:** run the differential with the new generators and capture the raw output under `evidence/stb_image/`. **A divergence is a real translation bug and stops this phase** - report it before the mutation re-run. Order matters: a kill vector that reveals a translation bug is worth more than any score movement.
  * **Step 4 - mutation re-run of the survivors only:** exactly the **109** missed mutants, with A6d's settings (`TMPDIR=~/.cache/verimun-a6f-scratch` disk-backed, `-j 2`, `CARGO_INCREMENTAL=0`, `--build-timeout 900`, `--timeout-multiplier 6`, M = 730 s). Selection by `--re` with an alternation of the exact names, **validated with `cargo mutants --list` against the expected set before the run** (the A6d lesson).
  * **Reporting:** all three score treatments plus the equivalent-mutant-excluded variant, raw counts, no single headline number; write-up `evidence/stb_image/MUTATION_A6f.md`.
  * **Cost (measured basis):** A6d tested 50 mutants in 2 h at `-j 2`, so 109 is ~4-5 h; the generator addition and the differential are the other cost driver, and step 1 is seconds.


* **A8 (2026-10-15, revised 2026-10-16 after operator review; Approved - the operator approves this before any run): the v0.1 evidence freeze.**
  * **Purpose:** make every published number regenerable at one revision, so a reader can check any figure against a single commit. This is M1 of `docs/roadmap.pdf`.
  * **Frozen revision (recorded before run 2, not after):** the operator records the commit at the start of the freeze and turns `MEASUREMENT_LOCK` **on before run 2** and keeps it on for the whole window, so nothing can move under the runs. The `v0.1-evidence` tag must point at a commit whose `targets/stb_image/core`, `targets/stb_image/harness`, `targets/stb_image/oracle`, `verimun-diff` and `Cargo.toml` are **byte-identical** to that recorded commit; if any differs at tag time, the freeze is void and restarts. The recorded hash goes in the write-up and in the lock's base line.
  * **Frozen scope:** PNG and JPEG. The other seven formats stay untranslated and are out of scope by decision.
  * **Order: run 1 is the JPEG out-of-memory replay**, moved ahead of everything else on 2026-10-16 so that a Rust fix it forces cannot invalidate the runs that follow.
  * **Runs:**
    1. **JPEG out-of-memory replay against the C under the same memory limit.** If the C also fails to allocate, criterion 4 passes on measurement; if the C survives, it is a Rust defect: fix it, re-verify, and only then continue. Input: the 839-byte fuzz artifact preserved as `evidence/stb_image/oom/oom-6b0c7bc3`.
    2. PNG differential to at least 1,000,000 generated cases. **Cited evidence:** `evidence/stb_image/diff_run.jsonl`, the `gen`/`png` line (**99,138 compared** at the freeze start). The report's criterion row reads **104,130 = 99,138 generated + 4,992 zlib-API**, with 859,225 truncation prefixes listed separately - the two numbers are not in conflict, and any write-up must say which one it means. **Reference build:** `SB_ORACLE=release_nosimd`, so this run shares the stated `-O2 -fwrapv -DSTBI_NO_SIMD` reference with the JPEG run (operator decision 8, 2026-10-16). The sanitized default (`AsanZero`) is a **cross-check only**, and any difference between the two references is reported rather than resolved silently.
    3. JPEG differential to at least 1,000,000 generated cases (990,181 at the freeze start; the A4 run of this size took 251 s).
    4. Speed: JPEG against the scalar and the SSE2 C; PNG re-measured (the 2026-10-07 numbers are stale).
    5. Interop **with the stated `-O2 -fwrapv -DSTBI_NO_SIMD` reference** (the current `-O1` scalar reference must be changed first), upstream tests, the threaded test, 30-minute PNG and JPEG fuzz runs, clippy, and the anti-cheat self-test.
    6. Full-core mutation at the frozen commit (about 2,700 mutants; estimate 10-14 h at `-j 2`), then triage the new survivors. The A6-family picture is reported separately and stays as it is.
    7. Regenerate README and `report/index.html`; run the evidence-auditor and red-team passes over every published sentence and fix what they find.
  * **Stop rules: a divergence OR a crash in any run stops the freeze.** Classify it, fix or record it, publish it if it is a finding; then resume from that run if the frozen revision did not change, or restart from run 1 if the fix touched `core` or the harness (which also re-records the revision).
  * **Reporting:** all three score treatments; blind-vs-hardened labelled as a pair; equivalents labelled unconfirmed with the current wrong-call rate; no single headline number.
  * **Long runs:** the operator launches them in `tmux` (ruling 2026-10-16). The exact commands are in `docs/A8_RUNBOOK.md`; this amendment authorises no daemon, unit or scheduler.
  * **Gate:** `make report` at tag `v0.1-evidence` shows every computed section CURRENT, with 0 evidence-auditor mismatches.
  * **A8 results (2026-10-20):** PNG 1,011,414 compared and JPEG 1,010,145 compared, each at least 1,000,000 with 0 divergences; fuzz 30 min per family, criterion 4 passes on measurement; A8b mutation 94.41/94.36/93.38; PNG speed 1.25x and JPEG 361 decoded files; report/tagcheck PASS at e495ce0. See docs/REPORTS.md.

* **A9 (2026-10-16, PROPOSED - the operator approves this before it runs): the zero/pattern uninitialized-memory check over TRACTOR's public test corpus.**
  * **Why:** TRACTOR's benchmark drops inputs that trip ASan/UBSan and checks uninitialized-memory cases separately with MemorySanitizer. verimun-diff already carries the thing that check needs - an oracle built twice, once zero-initialising heap and once pattern-initialising it - so the same question can be asked of their corpus, and the answer is comparable to theirs.
  * **Prerequisites:** the corpus itself (TRACTOR PUBLIC-Test-Corpus, MIT, plus its UB vector list) is not in this repo and has never been fetched here; the exact revision and a hash go in the write-up or the run is not reproducible. This amendment needs a network fetch first, and **that fetch is an operator decision** (`DECISIONS.md`).
  * **Scope:** third-party C programs and their vectors only. It does **not** touch `targets/stb_image/core`, the harness generators, the shims, or any existing evidence file. No Rust translation is involved, which is why it can start any time after M0 without waiting for the freeze.
  * **Method (pre-registered, before any vector is run):**
    1. build each program twice, once with the heap zero-initialised and once pattern-initialised (the same two variants the stb_image oracle already uses), compiling each program with `clang` at the corpus's own flags;
    2. run **every** vector in the corpus's vector list against both builds, capturing stdout, stderr and exit status;
    3. a vector whose observable output differs between the two builds is **flagged** as depending on uninitialized memory;
    4. compare the flagged set against the corpus's `has_ub` tags and report a 2x2: flagged-and-tagged, flagged-not-tagged, tagged-not-flagged, neither. The disagreements are the result; the agreements are the control.
  * **Controls:** the unmutated stb_image oracle must reproduce its known answer (5,162 flagged among 60,910 sampled in the 2026-10-09 JPEG run) before any third-party program is built; a program whose two builds are byte-identical binaries is reported as such rather than flagged.
  * **Reporting:** one table per program with the four counts, the raw per-vector logs, and a short write-up naming the disagreements; no claim about Rust, and no comparison against MemorySanitizer (that is a separate M3 item). Nothing goes to TRACTOR or onto their repo without the operator - `DECISIONS.md`.
  * **Cost:** small per program (build twice, run the vectors); the whole corpus is bounded by however many vectors it holds, so it is hours, not nights.

* **A10 Approved (2026-10-17, registered AFTER runs 2-3 - deliberately, because the decision depends on their result): pin the C reference against uninitialised stack.**
  * **What the stop showed:** runs 2 and 3 diverged (PNG 273, JPEG 1). All 273 PNG repro files replay with **0 divergences** against `worker_release_nosimd` built with `-ftrivial-auto-var-init=zero` added, and all 273 diverge without it. MSan traces the value to `stbi_uc palette[1024]` in `stbi__parse_png_file` (`stb_image.h:5080`) - an upstream defect, **F-5** - stored through `stbi__expand_png_palette:4972` and `stbi__convert_format:1785` into output pixels.
  * **Change:** `worker_release_nosimd` is built with `-ftrivial-auto-var-init=zero` in addition to the calloc heap. The stated equivalence target becomes **clang -O2 -fwrapv -DSTBI_NO_SIMD with a zero-initialised heap AND stack**; `BENCHMARK.md` and the README say so, and cite F-5 as the reason.
  * **Publishing rule:** the plain-build count is published alongside the corrected one - the run-2 count (**273 divergences in 991,566 compared**) and the diagnostic replay total (**2,122 diverging requests across 186 of the 273 repro files**, counted over every file) are published alongside the corrected figure; all of them are explained by F-5, and no Rust change is implied. The JPEG divergence is classified as a harness gap (untranslated TGA loader, decision 11), not a Rust bug.
  * **Revision and order:** the oracle changes, so this is a new revision. Run 1 (the OOM replay) still has no result and comes first; the lock goes on before run 2; run 2 is repeated under the new oracle; run 3 is repeated only if the classifier change alters its set.
  * **Not included:** the classifier fix for untranslated-loader successes (decision 11) and any Rust change.


* **A11 Approved (2026-10-17, registered AFTER run 3 - deliberately: the classification decision comes from run 3's evidence): classify by the loader that actually ran.**

**REVERTED 2026-10-17, after its own 1M runs regressed the harness.** The `family` byte is used by the harness as a *compared field* and as the per-family attribution key, so making it reader-dependent manufactured divergences on query ops (`family c=9 rust=0` / `c=9 rust=5`) and moved about 106k cases out of the jpeg family. The three post-A11 result files are committed unchanged as the regression evidence (`png_gen1m_a10.jsonl`, `png_gen1m_asan_a10.jsonl`, `jpeg_gen1m_a10.jsonl`), and `tools/check_family_counts.py` reproduces it against the pre-A11 baselines. Worker and `pre_compare` are back to pre-A11 behaviour; the intended fix needs a separate, non-compared loader channel (A12 below).
  * **What run 3 showed:** the single JPEG divergence was the C decoding through **TGA** - `tga_test = 1`, `stbi_loadf` returns 51x44 comp=1 having consumed all 502 bytes, while Rust returned `unknown image type`. TGA is **not translated** here, so the correct classification is *unsupported*, not a divergence. Probe: `proposals/jpeg_loader_probe.c`.
  * **Why the current classifier missed it:** `is_cb_prefix_quirk` covers the case where the C also fails (Rust says `not translated`, or both sides are null with a lone `src_pos` difference). It does not cover a **successful** load through an untranslated loader. The outcome family comes from `family_of()` in `worker_core.h`, a byte probe over the input, not from the loader that ran - so a successful TGA load can be compared as if it were a translated family.
  * **Change (applied 2026-10-17, before the freeze commit):** the worker's family probe now builds the **same reader the request uses** - memory, callbacks with the same read schedule, or a rewound file - and runs stb's own test order over it (`family_of_reader`, `worker_core.h`), instead of always probing memory mode. With the family then correct, `pre_compare` returns `Skip::UnsupportedCounted("loader_took_untranslated_format")` for any load whose C family is untranslated, so a successful TGA load is counted, not compared. No protocol field was needed: the outcome already carried a family byte, it was simply computed from the wrong reader.
  * **Verification:** a unit test (`a11_tests::untranslated_loader_success_is_counted_not_compared`) asserts the counted skip for a successful untranslated load, and `proposals/jpeg_loader_probe_a11.c` reports **family 8 (TGA)** for the run-3 file using the same reader logic as the worker. With this applied, a re-run of run 3 should report **0 divergences**, with the TGA cases visible in the skip counter rather than as divergences.
  * **Publishing rule:** the pre-fix count (1 divergence in 990,291 compared, classified as a harness gap) is published alongside anything measured after the fix.


* **A12 (2026-10-17, APPROVED and APPLIED before the freeze commit - operator conditions in the bullets below).**
  * **Why:** A11 tried to carry the loader identity in the existing `family` byte. That byte is compared against the Rust outcome and is the per-family attribution key, so any change to how it is computed moves cases and creates divergences (see the A11 revert note and `tools/check_family_counts.py`).
  * **Change (applied):** the outcome payload carries a **separate `loader_family` byte**; the worker fills it by replaying stbs own test order on the same reader the request uses (`family_of_reader`), which is how the loader is selected - instrumenting `stb_image.h` itself is impossible, it is a read-only upstream copy checked against `vendor-src`. `protocol.rs` decodes it into `Outcome.loader_family`, `compare` never looks at it, and `pre_compare` skips (counted as `loader_took_untranslated_format`) only when the load **succeeded**, a real loader ran (`loader_family <= 8`), and that loader is untranslated. `family` is untouched, so attribution and the compared field are back to pre-A11.
  * **Verification done (operator conditions):** (1) landed before the freeze commit; (2) divergence samples are now capped **per family** (40 each) in `verimun-diff/src/run.rs`, so one family cannot use up the budget; (3) the gate below, with the allow lines committed here before any re-run; (4) `div_unknown_*` files replay at **0 divergences**, the callback-mode loader probe reports family **8 (TGA)** for the run-3 file, two unit tests cover the rule (success + untranslated -> skip; failure or no-loader -> not skipped), and a **100k PNG smoke** (`smoke100k_post_a12_png.jsonl` vs `smoke100k_pre_a12_png.jsonl`) matches the pre-A12 per-family shape exactly. The file-mode rewind defect found in review is fixed and covered by a **shim-subject corpus smoke that includes file mode** (`shim_smoke_a12.jsonl`): 0 divergences on every line. **Not yet done:** a request-level replay of the TGA file, because that request is generator-only; it needs a `one` command in `sbdiff` (proposed) and the 1M gate exercises it end to end.
  * **Gate, after every 1M run (operator condition 3):**
    * PNG: `python3 -I tools/check_family_counts.py evidence/stb_image/<png run>.jsonl --baseline evidence/stb_image/png_gen1m.jsonl --allow png:divergences=-273`. The baseline is the **pre-A10 plain build**; A10 (zero heap and stack) removes exactly those 273 F-5 divergences, so the declared move is -273 and nothing else. Declared here **before any run**.
    * JPEG: the same against `jpeg_gen1m_v01.jsonl` with exactly these declared moves: `--allow jpeg:divergences=-1 --allow jpeg:unsupported=+1 --allow jpeg:compared=-1` (the single TGA case moves from a divergence to a counted skip, so it also leaves `compared`). **`jpeg:compared=-1` was added 2026-10-18 after the run-3 STOP: arithmetic consequence of the declared move, omitted by mistake; `jpeg_gen1m_a12.jsonl` and its log are kept unchanged.**
    * Any other difference stops the freeze and is reported before anything else runs.

* **A13 (2026-10-20, APPROVED - registered after the fact): gate and evidence-record repairs made after their STOPs.**
  * **Status and scope:** This amendment is registered after the fact. It records tool/gate changes and the criterion-4
    definition; it does not change measured code, and no core/harness/oracle/verimun-diff path changed. Approved
  * **A13.1 run 6 post-run gate rewrite (commit a07d835).** The run 6b post-run gate STOPped on 2,324 logs containing
    "only N comparisons"; 0 of those logs lacked another real failure. verimun-diff is fail-fast, so concurrent tests abort
    with only-N after the first real failure. The gate now reads only-N as a failure only when the log has no other
    failure; the pre-check also greps only its captured diff_smoke output and requires 14 passed, not the whole scratch
    tree. The campaign was not re-run; the existing mutants_run_a8b evidence was retained.
  * **A13.2 fuzzcheck replaces the fuzz gate (commit 17985c1).** The fuzz step STOPped on fuzz_jpeg artifacts:
    two OOM inputs and one slow-unit; 0 crashes, 0 timeouts, and fuzz_png was clean. FUZZ_A8B.md measures the three
    artifacts against C release_nosimd, the Rust core and the shim. The fuzz step is not re-run. fuzzcheck verifies the
    report's VERDICT line and the artifact SHA256SUMS, writes the keyed marker, and lets lint follow.
  * **A13.3 upstream gate rewrite (commit 6ccbf491).** The upstream step STOPped on its gate, not on the tests: C
    image_test failed 2 of 119 itself, and the shim's 11 extra failures were all .bmp/.pgm/.ppm untranslated inputs
    (the shim returns NULL). The gate now reads the two *_cases.tsv files per case and stops only when a case passes on
    C and fails on the shim in a translated format (png/jpg/jpeg); untranslated-format cases are counted and listed as
    unsupported, and C's own failures are logged as C-FAIL. The re-run writes a8b_upstream_r2; a8b_upstream stays.
  * **Criterion 4 for combined-process OOMs.** The fuzzer's -rss_limit_mb=6144 is a limit on the whole process: the C
    oracle, the Rust core and ASan all share it. An OOM is a Rust-only criterion-4 defect only when C release_nosimd
    stays under the cap and the Rust core exceeds it. If C and Rust each stay under the cap but the combined fuzz binary
    exceeds it, record the per-implementation RSS and the combined RSS; classify the event as a harness memory-budget
    artifact, not a Rust-only failure. Label the combined number measured when the fuzz binary was run and inferred when
    it was not. The shim is not part of the fuzz target and is reported separately.
  * **A13.4 family-count share gate (after the run2b STOP, 2026-10-20).** run2b STOPped because --ignore-cases
    allowed cases/compared growth but still required unsupported exact: unknown unsupported 5,922 -> 6,037 while
    cases were 8,442 -> 8,610 (70.15% vs 70.11%, -0.03 pp). The gate now compares each family's unsupported/cases
    share within 0.5 percentage points of the baseline and keeps divergences exact against the declared allows.
    The failed png_gen1m_a13.jsonl and evidence/stb_image/a8_logs/run2b-20261020-230821.log stay as evidence; the
    re-runs write png_gen1m_a13b.jsonl and jpeg_gen1m_a13b.jsonl. APPROVED by the operator (Lance Shaffer), 2026-10-21


## TRACTOR public-corpus uninitialised-memory check (pre-registration, 2026-10-23)

**Status: awaiting operator approval; nothing has been run.**
**Status update:** Approved by operator 2026-10-23; run 1 executed 2026-10-23; superseded for auxiliary counts by run 2 (see Amendments T1-T4 and evidence/tractor/RUN2_SUPERSEDES_RUN1.md).

**Question.** Do the C programs in the DARPA TRACTOR public corpus produce output that depends on
uninitialised memory, and does a flag agree with the corpus's own has_ub labels?

**Corpus.** github.com/DARPA-TRACTOR-Program/PUBLIC-Test-Corpus, commit
37960ee08a7c644ee66e29855eca33903f702e67 (shallow clone, 2026-10-23). Licence: MIT. Quoted from
the repository's LICENSE: "MIT License. Copyright (c) 2026 Massachusetts Institute of Technology.
Permission is hereby granted, free of charge, to any person obtaining a copy of this software and
associated documentation files (the Software), to deal in the Software without restriction..."
The grant and disclaimer continue in the file; no other terms are added by this work.

**Batteries.** B01_synthetic and B02_synthetic, executable cases only (test_case/src/main.c exists):
54 cases and 1,168 vectors at the pinned commit (B01_synthetic: 43 cases, 221 vectors;
B02_synthetic: 11 cases, 947 vectors). Of those vectors, 81 carry has_ub (13 and 68).
Excluded: B01_organic, B02_organic, P00_perlin_noise, P01_sphincs_plus, P02_libgit2, Examples, and
every library-type case with no main.c. Reason: those need per-library drivers or external
dependencies, so the same two-build method would not be like-for-like. A case that does not build
under either build is reported as build_failed; it is never a pass and is excluded from the four
counts.

**Label field.** has_ub, optional in each test-vector JSON. README quote:
"has_ub": "overflow" // optional; if present, test is skipped. Definition used here: a vector is
tagged iff the key is present, whatever its value (a string description or 1). The values are the
corpus authors' descriptions; this work does not re-classify them.

**Method.**
- Same clang for both builds; clang --version is recorded in the run log.
- Build A: -O1 -g -ftrivial-auto-var-init=zero; heap shim fills the full usable block with 0x00.
- Build B: -O1 -g -ftrivial-auto-var-init=pattern; heap shim fills the full usable block with 0xA5.
- Heap shim: an LD_PRELOAD library calling the real allocator via dlsym(RTLD_NEXT). It wraps
  malloc, realloc, calloc, free, posix_memalign, aligned_alloc and memalign. malloc fills the full
  usable block (malloc_usable_size after the call), not only the requested bytes; calloc stays zero
  in both builds (C semantics); realloc fills only the newly grown bytes (old usable size before the
  call, new usable size after); free passes through; the three aligned allocators fill their full
  usable block. Program source is unchanged.
- Each case: compile test_case/src/*.c with the case's include directories, no corpus runner and
  no network. Build failure gives status build_failed.
- Each vector runs four times in this order: A1, A2, B1, B2. Each run gets a fresh empty working
  directory and a fresh empty HOME. The environment is fixed to TZ=UTC, LANG=C, LC_ALL=C, HOME,
  PATH and the vector's env entries; inherited variables are not passed. The fixed environment is
  recorded in the run log.
- argv, stdin and env come from the vector JSON; 10 s timeout (recorded as exit code 124); capture
  stdout, stderr and exit code; hash every regular file created or modified in the working
  directory (sha256).
- Nondeterminism: A1 vs A2 and B1 vs B2 are compared on stdout, stderr, exit code and output
  files. If either pair differs, the vector is recorded as nondeterministic and excluded from the
  flag counts and from the expected-output counts; it is reported as its own count.
- Flag: A1 vs B1. A vector is flagged iff stdout bytes differ, OR exit code differs, OR the set or
  hashes of output files differ. stderr is recorded but does not by itself flag. A timeout is an
  exit code.
- Expected output: for each build (A1 and B1 separately) evaluate the vector's expected fields:
  rc (default 0), stdout pattern (exact, or regex when is_regex is true) and stderr pattern.
  Absent fields are unconstrained. A build matches only if every present field matches.
- Controls: toy_uninit.c (reads one uninitialised stack int and one uninitialised heap byte, prints
  both) must flag; toy_clean.c (same shape, initialised) must not. Either control failing is a STOP,
  and no result is reported.

**Counts.** The four primary counts: flagged and tagged, flagged and not tagged, tagged and not
flagged, neither. Reported separately: nondeterministic vectors (A1 != A2); build_failed cases;
stderr-only differences (stdout, exit code and output files identical, stderr different); and
un-tagged vectors whose expected output matches exactly one build and not the other. build_failed
and nondeterministic vectors are excluded from the primary counts.

**Output.**
- Raw JSONL: evidence/tractor/raw_<corpus commit>.jsonl, one record per case, vector and variant
  (stdout sha256, stderr sha256, exit code, file hashes, status).
- Summary: tools/tractor/summarize.py reads the JSONL and writes evidence/tractor/summary.json and
  summary.md. No hand-typed numbers.
- Flagged-and-not-tagged list: program, vector path, first differing byte offset, and a 16-byte hex
  window on each side.
- TRACTOR_UNINIT.md: what a flag does and does not prove.
- No files outside tools/tractor/ and evidence/tractor/ are added, and no stb_image frozen path is
  touched.

**Interpretation.** A flag means the program's observable output depends on uninitialised memory in
that build. It is not proof of a bug in the corpus, and a non-flag is not proof of cleanliness: the
differential only sees output, and both builds use the same compiler.

**Approval conditions (2026-10-23, operator commit 7daa06c).** Two additions, now part of this
pre-registration: every vector also runs B2, with nondeterminism checked under both builds (A1 vs A2
and B1 vs B2); and malloc fills the full usable block rather than only the requested bytes, with the
aligned allocators and the grown part of realloc treated the same way.

**Freeze.** This section is committed before any run. The corpus commit is pinned above. If the
harness or method changes after approval, a new amendment is committed before the changed run, and
both results are reported.

APPROVED by the operator (Lance Shaffer), 2026-10-23, with two additions to make before the run: each vector also runs B2 (non-determinism checked under both builds), and the malloc shim fills the full usable size.

### TRACTOR Amendment T1 (2026-10-24, decided after seeing results)

**Status: Approved by operator 2026-10-24 before the run-2 rerun.**

**Why this amendment exists.** The first run built each variant as a differently named file
(<case>_a and <case>_b). B01_synthetic/007_errno_pow test10 prints argv[0], and its expected
stderr requires the path to end in /driver; the A/B stderr difference and the expected-output
failure are therefore harness artifacts, not uninitialised memory
(evidence/tractor/B01_007_errno_pow_test10.md).

**Change.**
1. For each case, build the zero variant and the pattern variant each as a file named driver, in
   separate directories: <work>/a/driver and <work>/b/driver.
2. Each run gets a fresh empty working directory; copy the variant's driver into that directory
   and invoke it as ./driver. Both variants therefore see the identical relative argv[0],
   ./driver.
3. Do not normalize argv[0] in the comparison. The comparison stays stdout bytes, exit code, and
   the output-file set and hashes; stderr-only remains a separate count. The driver file is
   excluded from the output-file snapshot.
4. The corpus expected-output check is evaluated against the same ./driver invocation.

**Reporting.**
- Keep the old raw JSONL and summary files unchanged; old auxiliary counts are marked superseded
  in a new evidence/tractor/ markdown file.
- The rerun writes a new raw JSONL and a new summary. Primary counts are recomputed from the new
  raw JSONL, not reused.
- The rerun reports, for EVERY vector (not just aggregate counts), the old bucket and the new
  bucket, and lists every vector whose bucket changes. Buckets: flagged_and_tagged,
  flagged_not_tagged, tagged_not_flagged, neither, nondeterministic, build_failed, bad_json.
  Auxiliary fields (stderr_only, match_a, match_b) are reported per vector as well.
- No count from the first run is edited; the first run remains as evidence.

**Freeze.** This amendment is committed before the rerun. The corpus commit stays
37960ee08a7c644ee66e29855eca33903f702e67.

### TRACTOR Amendment T2 (2026-10-24, decided after seeing results: scope)

**Status: Approved by operator 2026-10-24 before the run-2 rerun.**

**Executed scope in run 1.** 53 cases / 1,168 vectors of the corpus's 127 B01_synthetic +
B02_synthetic cases / 1,528 vectors. 54 cases were selected by the old main.c rule;
B01_synthetic/008_long_run has main.c but zero test vectors, so it contributed no records.
The distinction is: 54 selected, 53 executed with at least one vector.

**Skipped groups, verified over all 127 cases.**
1. 69 _lib cases: all 69 CMakeLists.txt define add_library; 0 define add_executable; 0 source
   files define main; 323 vectors. Vectors use lib_state_in and lib_state_out. The driver-build
   method does not apply without the corpus's library driver.
2. 4 non-_lib cases: macrodepth_add_5, macrodepth_mul_4, macrodepth_sub_6, container_of. All four
   define add_executable(driver ...); they were skipped only because the harness required
   test_case/src/main.c. They contribute 37 vectors (12 + 12 + 12 + 1).
3. B01_synthetic/008_long_run has main.c and 0 vectors; it is selected but contributes no record.
   No other synthetic case group was skipped.

**Documented macrodepth configuration.** The corpus itself documents the build flags: each
macrodepth case has test_case/configuration.json listing OP and REPEAT, and CMakePresets.json sets
them for the test preset: add_5 OP=add REPEAT=5; mul_4 OP=mul REPEAT=4; sub_6 OP=sub REPEAT=6.
These values are documented, not inferred from the case name.

**Decision for the rerun.**
- All four non-_lib cases join the rerun: container_of (add_executable(driver
  src/container_of.c), one vector carrying has_ub) and the three macrodepth cases, built with the
  OP and REPEAT values from their CMakePresets.json.
- The 69 _lib cases stay out: no executable target, library-state vectors, no main; the
  driver-build method cannot apply without the corpus library driver.
- 008_long_run stays in the selected count but contributes no vector.
- Run 1 stays published as run 1. The rerun totals differ by design because of the new vectors:
  expected 57 cases / 1,205 vectors (53 + 4 cases, 1,168 + 37 vectors), subject to the build
  succeeding for the four added cases. A build failure is status build_failed, not a pass.

**Per-vector reporting.** For the rerun, every vector has an old and a new bucket; new vectors
(container_of test0 and the 36 macrodepth vectors) get "new (no old bucket)". List every vector
whose bucket changes.

### TRACTOR Amendment T3 (2026-10-24, decided after seeing results: known-unstable crash vectors)

**Status: Approved by operator 2026-10-24 before the run-2 rerun.**

**Known-unstable vectors.** Two vectors are declared known-unstable on the 20-run-per-variant T1
scan in evidence/tractor/sibling_signal_scan.jsonl (summary in sibling_signal_scan.md):
- B01_synthetic/009_stack_buffer_overflow/test_vectors/test09_overflow_int2.json: zero 15 x rc -11
  and 5 x rc -7; pattern 18 x rc -11 and 2 x rc -7. The committed counts are 7/40 rc -7 in the
  T1 scan (zero 5/20, pattern 2/20) and 11/80 rc -7 in evidence/tractor/test09_runs.jsonl. An
  earlier unsaved sample is not relied on.
- B02_synthetic/strcpy/test_vectors/61.json: zero 20 x rc -11; pattern 20 x rc 0 with 20 distinct
  outcomes. Run 1 recorded status nondeterministic, tagged true, flag None, match_a None,
  match_b None; the raw record has no bucket field, so its derived bucket is nondeterministic.
The other run-1 signal vectors from the scan are stable within variant:
011_uninit_char_ptr bad, 012_uninit_int_ptr bad, 017_signed_length_confusion test01 and test08,
022_stdlib_div test06, and B02_synthetic/strcpy 58. Their zero/pattern difference is the expected
uninitialised-memory flag, not within-variant instability.

**Rule.** These two may change primary bucket between run 1 and run 2 without stopping the run.
They are listed in a separate "unstable" section of the run 2 report with their old and new
buckets, and excluded from the primary-change stop check. All other primary changes remain stops.

**Evidence.** evidence/tractor/test09_runs.jsonl, evidence/tractor/TEST09_UNSTABLE.md,
evidence/tractor/sibling_signal_scan.jsonl, evidence/tractor/sibling_signal_scan.md.

**Run 1.** Run 1 is not edited. Its test09 vector stays as recorded; the run-2 report will show its
old bucket next to the new one.

**Aborted attempt.** evidence/tractor/raw2_37960ee08a7c644ee66e29855eca33903f702e67_ABORTED_include_bug.jsonl
is the raw file from the aborted run-2 attempt whose builds omitted test_case/include. It is kept as
evidence of that attempt and is not used for counts.


### TRACTOR Amendment T4 (2026-10-25, decided after seeing results: 015_return_stack_buffer bad.json)

**Status: Approved by operator in Discord 2026-10-25 01:36 before the run-2 rerun (48cbb56, harness a7044d4). Run-2 counts independently recomputed by Claude from raw2.**

**Question.** The run-2 record for B01_synthetic/015_return_stack_buffer test_vectors/bad.json disagrees with
run 1. Run 1: status nondeterministic, tagged true, flag null (A1/A2 both 17 bytes "helperBad string\n",
B1 7 bytes of garbage, B2 1 byte "\n"). Run 2: status ok, flag true, match_a/match_b true,
bucket flagged_and_tagged (A1/A2 17 bytes, B1/B2 both 1 byte "\n"). The question was whether T1 (driver
naming, ./driver in a fresh cwd) caused that change.

**Scan.** evidence/tractor/test015_runs.jsonl, written by evidence/tractor/test015_diagnose.py: 20 runs per
variant per invocation, 80 rows. An outcome is the triple (rc, stdout sha256, stderr sha256).
- mode a, run-1 invocation (argv[0] = long absolute path to .../B01_synthetic_015_return_stack_buffer_a
  or _b): zero 1 distinct outcome, rc 0 x20, stdout bf78647af8509618fced291de6828432841061a8ff3e054c2c38c8df4f4dab8a
  (17 bytes "helperBad string\n"); pattern 12 distinct outcomes, rc 0 x20, of which 9 x the 1-byte "\n"
  (01ba4719c80b6fe911b091a7c05124b64eeece964e09c058ef8f9805daca546b) and 11 x single-occurrence garbage
  (stdout_len 3 or 7).
- mode b, T1 invocation (binary copied to a fresh cwd as ./driver, argv[0] = "./driver"): zero 1 distinct
  outcome, rc 0 x20, stdout bf78647a... (17 bytes); pattern 9 distinct outcomes, rc 0 x20, of which 12 x the
  1-byte "\n" (01ba4719...) and 8 x single-occurrence garbage (stdout_len 7).
stderr was empty and rc 0 in all 80 runs.

**Rule applied.** The fixed rule for this case was: (b) has one distinct outcome per variant and (a) has more
than one in either variant is a T1 effect; (b) has more than one distinct outcome in either variant adds the
case to the UNSTABLE set with its counts. Here (b) has 9 distinct outcomes in the pattern variant, so the
second branch applies.

**Decision.** B01_synthetic/015_return_stack_buffer/test_vectors/bad.json is a genuine nondeterministic case,
not a T1 effect, and joins the UNSTABLE set with the counts above: zero 1/20 distinct in both invocations;
pattern 12 distinct in the run-1 invocation and 9 distinct in the T1 invocation, with 9/20 and 12/20
respectively producing the 1-byte "\n". Its run-2 record is therefore reported in the unstable section with
its old and new buckets and excluded from the primary-change stop check, exactly as the two T3 vectors are.
Run 1 is not edited.

**Not done.** tools/tractor/run2.py is not edited by this amendment, and no run is rerun under it. The
UNSTABLE entry takes effect only after operator approval; the edit and the rerun are separate steps.

**Evidence.** evidence/tractor/test015_runs.jsonl, evidence/tractor/test015_diagnose.py,
evidence/tractor/raw2_37960ee08a7c644ee66e29855eca33903f702e67_ABORTED_015_stop.jsonl,
evidence/tractor/run2_ABORTED_015_stop.out.

### TRACTOR Amendment T5 (2026-10-27, revised 2026-10-28, decided before run 3: library cases)

**Status: Approved by operator 2026-10-29 before run 3.**

**Question.** Do the library-type (`_lib`) cases in the B01/B02 synthetic batteries return state,
stdout or stderr that depends on uninitialised memory, and does the zero-vs-pattern method of run 2
carry over to their corpus runners?

**Scope.** The 69 `_lib` cases in B01_synthetic (42) and B02_synthetic (27), 323 vectors (195 + 128)
at corpus commit 37960ee08a7c644ee66e29855eca33903f702e67, each with its corpus `runner/` built against
the corpus's `tools/cando2`. Excluded: B01_organic (38 `_lib`), B02_organic (42), P01_sphincs_plus (80),
P00_perlin_noise, P02_libgit2 and Examples. Reason: this is a like-for-like extension of run 2's two-build
method to the synthetic library cases, not a corpus-wide library claim.

**Vectors without lib_state_out (9).** These are compared on stdout/stderr only; they have no post-run
state to compare:
- B01_synthetic/009_stack_buffer_overflow_lib/test_vectors/test07_overflow_buf2.json
- B01_synthetic/010_integer_overflow_lib/test_vectors/overflow.json
- B01_synthetic/011_uninit_char_ptr_lib/test_vectors/bad.json
- B01_synthetic/012_uninit_int_ptr_lib/test_vectors/bad.json
- B01_synthetic/015_return_stack_buffer_lib/test_vectors/bad.json
- B01_synthetic/016_divide_by_zero_float_lib/test_vectors/test04.json
- B01_synthetic/019_integer_overflow_char_max_multiply_lib/test_vectors/bad.json
- B02_synthetic/matrix_mult_lib/test_vectors/test05.json
- B02_synthetic/task_manager_lib/test_vectors/test01.json

**Build.** Per case and per variant, exactly:
```
cmake -S test_case -B build-ninja -G Ninja -DCMAKE_C_COMPILER=clang -DCMAKE_BUILD_TYPE= \
  -DCMAKE_C_FLAGS="-O1 -g -fno-omit-frame-pointer -ftrivial-auto-var-init=<zero|pattern>" \
  -DCMAKE_EXPORT_COMPILE_COMMANDS=ON
cmake --build build-ninja
```
plus `--preset test` where the case carries a CMakePresets.json (none of the 69 does). The runner is
built with `cargo build --release` under rustup toolchain 1.94.1, the corpus `rust-toolchain.toml` pin,
from the case's `runner/` directory. Per case the raw JSONL records the exact configure/build commands,
clang and rustc versions, the variant build directories and the runner command. A build failure stops
the run (see Gates); it is never a pass.

**Runs.** Four runs per vector: A1 and A2 with the zero build, B1 and B2 with the pattern build. Each run
gets a fresh empty working directory and a fresh empty HOME. The heap shim is run 2's
`tools/tractor/heap_shim.c` as `LD_PRELOAD`, with `TRACTOR_FILL=zero` for A and `TRACTOR_FILL=pattern`
for B; the environment is TZ=UTC, LANG=C, LC_ALL=C, HOME, PATH plus the vector's env entries. Each vector
is run with `--timeout 10`. After each run the fresh working directory is snapshotted: every regular file
is recorded as (relative path, size, sha256), as run 2 does. A timeout is recorded as a timeout and is
also an exit-status observation.

**Observation.** Every run records: the runner process's exit status (exit code, or the signal number if
it was killed), the timeout flag, stdout, stderr, the post-run state, and the output-file snapshot.
- State is the `LibRunOutput.state` Debug text, compared byte for byte, not parsed. It is extracted from
  the runner's `-l verbose` stdout as follows: the state text starts at the line `LibRunOutput {` and
  ends immediately before the first subsequent line matching `^    timed_out:`. If that block is absent
  (crash before the dump, kill, or timeout), state = null; the run is still recorded and is never skipped.
- The only normalization is dropping the line matching `^From ".*/test_vectors/.*" got JSON:`, which
  names the variant directory; everything else in stdout, state and stderr is kept as-is.

**Comparison.** A1 and B1 are the two builds; A2 and B2 are the repeats.
- Flag: A1 vs B1 differ in the state text, OR stdout bytes (after the one normalization), OR exit status,
  OR the output-file set (paths, sizes or hashes). A timeout counts as an exit-status difference. stderr
  alone does not flag.
- nondeterministic: A1 vs A2 or B1 vs B2 differ in state, stdout, stderr, exit status or the output-file
  set. Nondeterministic vectors are excluded from the flag counts and reported separately, as in run 2.
- match_a / match_b: the runner verdict is `Pass` under the zero build (A) / the pattern build (B).
- Buckets are run 2's: flagged_and_tagged, flagged_not_tagged, tagged_not_flagged, neither; tagged means
  the `has_ub` key is present, whatever its value. Reported separately: nondeterministic, build_failed,
  bad_json, and stderr_only (stderr differs while state, stdout, exit status and output files do not).
  build_failed and bad_json are excluded from the four counts.

**Gates.** (1) The library control is committed at `tools/tractor/controls_lib/` in this commit and the
gate builds and runs those committed sources: one C library with an uninit-reading function and a clean
function, one cando2 `harness!` runner and one vector each. Its only out-of-tree input is the corpus
cando2 crate at the pinned `/tmp/tractor-corpus/tools/cando2` path. Probe result 2026-10-27:
`uninit_read` returned 0 under zero and -1431655766 (0xAAAAAAAA) under pattern, and the runner reported
the mismatch; `clean` returned 42 under both. If `uninit_read` does not differ, or `clean` differs,
the run aborts with no result. (2) The run aborts before any case if `git status --porcelain -- tools/tractor`
is not empty; the Verimun harness sha (`git rev-parse HEAD`) is recorded in the raw3 header and summary3.
(3) Any build failure stops the run. (4) No result is reported from a partial run.

**Reporting.** New files `evidence/tractor/raw3_37960ee08a7c644ee66e29855eca33903f702e67.jsonl` (one
record per case, vector and variant), `summary3.json` and `summary3.md`. `tools/tractor/summarize3.py`
writes the summary; `tools/tractor/recompute3.py` re-derives every bucket from the raw JSONL alone, ignoring
any stored bucket field. Run 1 and run 2 raw and summary files are not edited. The three UNSTABLE vectors
from T3/T4 (B01_synthetic/009_stack_buffer_overflow test09, B02_synthetic/strcpy 61.json,
B01_synthetic/015_return_stack_buffer bad) are executable cases and do not apply to this scope.

**Feasibility evidence (probe 2026-10-27/28, /tmp only, not scored).** The Examples `_lib` case built
with CMake and its runner with the pinned 1.94.1 toolchain; a 1.99.0 build and the 1.94.1 rebuild produced
byte-identical runner output. CMake accepted the injected `CMAKE_C_FLAGS` and `compile_commands.json`
shows `-ftrivial-auto-var-init=zero` / `=pattern` on the case source in both variants. The runner's
normal JSON report has only stdout/stderr (1a); `-l verbose` prints the post-run state; `-w` writes a
generated-state vector and cannot be combined with `--vectors`. The heap shim loads and runs inside the
Rust runner process without changing rc or output. `unshare -n true` fails unprivileged on this machine
(`unshare: unshare failed: Operation not permitted`), so the run does not claim network isolation.
