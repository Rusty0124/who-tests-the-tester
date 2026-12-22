# Mutation report — PNG slice (Amendment A1)

Source of truth: `evidence/stb_image/mutants_run_png/mutants.out/{outcomes.json,debug.log,lock.json}` (backup: `mutants_run_png_BACKUP_20261008`, untouched).
**`evidence/stb_image/mutants.log` is STALE** (10:01 EDT, an earlier crash-looped attempt that included jpeg.rs/info.rs). It is not cited anywhere here.

## Run facts
* Tool: cargo-mutants **27.1.0** (lock.json, outcomes.json).
* Start 2026-10-08T16:41:08Z (12:41 EDT); end 2026-10-09T00:10:53Z (20:10 EDT); wall ≈ 7 h 30 min.
* Command: the operator reports a direct `timeout 28800 cargo mutants ...` invocation. The full argv was **not recorded** in the outputs. What debug.log does show: packages mutated = `stb_image-core`; test packages = `stb_image-core` + `stb_image-harness`; `--profile=fastcheck`; auto test timeout 90 s; unmutated baseline succeeded. Files were limited to the 5 PNG-slice files (A1). I did not reconstruct flags beyond that.
* Parallelism: debug.log contains a single worker thread (ThreadId 3) for all 9710 worker log lines, i.e. the run effectively used one job (the jobserver shows 12 tasks, which is a different thing).
* Mutated-tree copy: `/tmp/cargo-mutants-overnight-rust-2-avaeq7.tmp`.

## Totals (recomputed from outcomes.json; match NEXT.md)
1216 mutants: caught 862, missed 210, timeout 45, unviable 99. Viable = 1117.

| Treatment | Score |
|---|---|
| timeouts counted as caught: 907/1117 | **81.2 %** |
| timeouts excluded: 862/1072 | **80.4 %** |
| timeouts counted as missed: 862/1117 | **77.2 %** |

## Per file (caught / missed / timeout / unviable)
| file | C | M | T | U | score, T=caught | score, T excluded | score, T=missed |
|---|---|---|---|---|---|---|---|
| convert.rs | 110 | 106 | 2 | 52 | 51.4 % | 50.9 % | 50.5 % |
| ctx.rs | 65 | 41 | 8 | 6 | 64.0 % | 61.3 % | 57.0 % |
| lib.rs | 37 | 2 | 0 | 5 | 94.9 % | 94.9 % | 94.9 % |
| png.rs | 389 | 37 | 13 | 31 | 91.6 % | 91.3 % | 88.6 % |
| zlib.rs | 261 | 24 | 22 | 5 | 92.2 % | 91.6 % | 85.0 % |
| **total** | 862 | 210 | 45 | 99 | 81.2 % | 80.4 % | 77.2 % |

## Verdict against the pre-registered target
BENCHMARK criterion 5: score ≥ 80 % (caught/(caught+missed)), reporting timeouts counted as caught and excluded. Met on both of those pre-registered treatments (81.2 %, 80.4 %), but narrowly; it is missed (77.2 %) if timeouts are counted as missed, which the criterion does not require. The aggregate hides weak files: convert.rs (~51 %) and ctx.rs (~61–64 %) are far below 80 %. 147 of the 210 survivors are in those two files (Tasks B–D address them).

## Tooling note
`tools/mutants_summary.py` defaulted to the folder `mutants_run` (not `mutants_run_png`). I fixed it by adding optional arguments (`run` dir, output name; defaults unchanged) and ran: `python3 -I tools/mutants_summary.py stb_image mutants_run_png mutants_summary_png.json`. Its `score` field counts timeouts as caught.

---

# Re-run on convert.rs + ctx.rs after Task C (Amendment A2, `m3-rerun`)

Pre-registered in BENCHMARK.md (A2) before the run. Output: `evidence/stb_image/mutants_run_convert_ctx_v2/mutants.out/` (summary: `mutants_summary_convert_ctx.json`, log `mutants_convert_ctx_v2.log`). cargo-mutants 27.1.0, 386 mutants, started 2026-10-08T21:42:16 EDT (01:42:16Z), ended 22:00 EDT (02:00:00Z), 18 min wall, `-j 2` (see A2 for why not 4). Exact command: `timeout 14400 cargo mutants -p stb_image-core --test-package stb_image-harness --test-package stb_image-core --profile fastcheck -j 2 --timeout-multiplier 6 --minimum-test-timeout 90 --file targets/stb_image/core/src/convert.rs --file targets/stb_image/core/src/ctx.rs -o evidence/stb_image/mutants_run_convert_ctx_v2`.

The first launch (`mutants_run_convert_ctx`, aborted after 4 mutants, all timeouts) is kept but not used; see the A2 note for why a fail-fast switch was added to the cargo tests before the real run. The fail-fast switch only skips remaining cases after a test has already failed.

Mutant count differs from the A1 run (390 → 386 listed at registration) because `convert.rs` and its callers changed slightly (F-4 fix) and `cargo mutants --list` was re-evaluated.

| file | caught | missed | timeout | unviable | T=caught | T excluded | T=missed |
|---|---|---|---|---|---|---|---|
| convert.rs | 192 | 22 | 0 | 52 | 89.7 % | 89.7 % | 89.7 % |
| ctx.rs | 109 | 3 | 2 | 6 | 97.4 % | 97.3 % | 95.6 % |
| **both** | 301 | 25 | 2 | 58 | **92.4 %** | **92.3 %** | **91.8 %** |

Before (A1, same two files): convert.rs 51.4 / 50.9 / 50.5 %, ctx.rs 64.0 / 61.3 / 57.0 %, combined 55.7 % (T=caught, 185/332), 54.3 % (T excluded, 175/322), 52.7 % (T=missed, 175/332).

**Verdict against A2:** criteria were "combined ≥ 85 % and each file ≥ 75 % (timeouts counted as caught)": **met** (92.4 %, 89.7 %, 97.4 %). The two timeouts are `ctx.rs:210 get8 += → *=` and `ctx.rs:225 at_eof delete !` (loops), consistent with being detected.

## The 25 survivors (none excluded from the score)
Classification by reading the code; none has been proven by an extra test.

| class | mutants | why |
|---|---|---|
| equivalent (b) | `addints_valid` 46:14 `&&→\|\|`, 46:10 `<→<=`, 46:19 `<→<=`; `mul2shorts_valid` 62:10 `<→<=`; `hdr_to_ldr` 286:22, 287:22 (clamp boundary: `z<=0` / `z>=255` give the same value); `vertical_flip` 240:14 (defensive guard on a consistent buffer); `ctx.skip` 241:14, 248:21; `malloc_sized` 78:14 `<→==` (negative size → huge usize → allocation fails anyway); `convert_format` 129:37 (only differs where C aborts on an assert: y==0 with req_comp out of range) | 11 |
| capacity hint / allocation failure only (c) | `malloc_sized` 78:5 (→`Some(vec![])`), 78:14 `<→<=` (size 0), 82:35 ×2; `convert_format` 140:29; `ldr_to_hdr` 253 ×4; `hdr_to_ldr` 279 ×4; `getn_extend` 264:38 | 14 |

The (c) group changes only the `Vec` capacity or the out-of-memory decision. Killing them needs allocation-failure injection (RLIMIT_AS or a failing allocator) on both sides; not done in this phase.

## Overall PNG-slice number
A mixed total is **not computed**: the A1 and A2 runs used different test suites and different source trees (F-3/F-4 fixes), so a merged number would mix runs. The honest statement is: png.rs/zlib.rs/lib.rs scores come from A1, convert.rs/ctx.rs from A2. A full PNG-slice re-run with the final suite is the right next measurement.

## Caveat found by red team #1 (REVIEW.md)
The F-4 `wrapping_mul` edit removed four `convert.rs:141` survivors from the mutant list (390 → 386); they were not killed. Keeping them as missed, the A2 numbers are: combined 303/332 = **91.3 %** (T=caught), 301/330 = 91.2 % (excluded), 301/332 = 90.7 % (T=missed). The criteria are still met. The A2 tests were also written after the A1 survivor list was known, and many A2 kills are in helpers with no PNG caller (reached via `testhooks`).
