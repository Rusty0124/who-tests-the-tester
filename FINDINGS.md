# FINDINGS — issues in the original C (stb_image.h v2.30, commit 2c980bb)

Both upstream-behaviour findings below were reported on 2026-10-12 as `nothings/stb` **#2012** and **#2013**; both are open with no reply as of 2026-10-15. Nothing else here has been reported or posted anywhere, and disclosure remains the owner's decision (rule 19).

## F-1: `memcpy(NULL, ..., 0)` for a zero-length IDAT chunk (benign UB)
* Where: `stbi__getn` (stb_image.h:1683), called from `stbi__parse_png_file` with `z->idata + ioff` where `z->idata == NULL`
  because the first IDAT chunk has length 0 (the buffer is only allocated when `ioff + length > idata_limit`).
* Effect: UBSan `nonnull-attribute` report ("null pointer passed as argument 1, which is declared to never be null"); no memory is accessed.
* Reproducer: a PNG whose first IDAT chunk has length 0 (any structure-mutated PNG from the harness, e.g. `evidence/stb_image/divergences/` when present).
* Upstream: duplicate search not yet done. **Label: unchecked** (do not claim novelty).

## F-2: cross-thread data race on the unknown-chunk failure string
* Where: `stbi__parse_png_file`, `static char invalid_chunk[]` (the source comment says "not threadsafe").
* Effect: two threads failing on different unknown critical chunk types read each other's chunk name through `stbi_failure_reason()`
  (`make threaded`: 14 of 20000 iterations leaked in the first run: `evidence/stb_image/threaded.txt`).
* Upstream: **known upstream (code comment)**; issue-tracker search not yet done.

## F-3 (Rust translation bug, fixed): `psd_is16` consumed bytes that C never reads
* Found by: the new all-family header differential (`sbdiff headers`, Task C of phase 2); 47 divergences in the first 100k cases, all `is_16_bit` on PSD-like headers.
* Cause: upstream `stbi__psd_is16` calls `STBI_NOTUSED(stbi__get32be(s))` twice. On non-MSVC compilers `STBI_NOTUSED(v)` is `(void)sizeof(v)`, which does **not evaluate** its operand, so upstream never skips the height/width and reads `depth` from right after the channel count. The Rust core evaluated the reads (the "obvious" intent), so it returned different answers (and consumed different bytes from callback sources).
* Fix: `core/src/info.rs` no longer reads those 8 bytes (bug-compatible, with a comment). After the fix: 0 divergences in 400k header cases.
* Upstream: the C behavior is an upstream bug (the function never returns 1 for a valid PSD on GCC/Clang: the misread depth is the high half of the height, which is 0 for every height below 65,536; MSVC builds are correct, because `STBI_NOTUSED` evaluates its operand there). Regression: upstream commit 655b2b1 replaced `(void) stbi__get32be(s);` with `STBI_NOTUSED(...)`; merged 2021-07-03, first released in v2.27. Unmerged upstream PR #1414 would also fix it. Reported upstream 2026-10-12 (one of `nothings/stb` #2012 / #2013), open with no reply as of 2026-10-15. **Label: unchecked** (no duplicate search done).

## F-4 (Rust latent defect, fixed): `convert_format` multiplication overflow with overflow checks on
* Found by: the new `convert` differential (`req_comp * x * y` computed in `i64` for 8-bit data with `x, y` near `u32::MAX`; panic "attempt to multiply with overflow" in the `fastcheck` profile).
* Effect: only in builds with overflow checks and only for inputs the PNG path cannot produce (PNG dimensions are capped at 2^24); in release builds the value wrapped and was then ignored because the earlier `mad3sizes_valid` check had already failed. Fixed with `wrapping_mul`; C returns NULL "outofmem" for these inputs and the Rust core now does too.

## F-5: uninitialised palette bytes reach the output for an undersized PNG palette

* Where: `stbi__parse_png_file` declares `stbi_uc palette[1024]` on the stack (`stb_image.h:5080`); PLTE fills only `pal_len` entries while `stbi__expand_png_palette` (line 4972) indexes it with every pixel value from the image, so a PNG whose indices exceed the declared palette length reads uninitialised stack bytes.
* Effect: decoded pixels depend on stack contents. MemorySanitizer reports `use-of-uninitialized-value`, value created at `stb_image.h:5080`, stored through `stbi__expand_png_palette:4972` and `stbi__convert_format:1785` into the output buffer. Full trace: `evidence/stb_image/FREEZE_STOP_20261017.md`.
* Reproducer: any of the 273 files in `evidence/stb_image/divergences/png-1m/`; the MSan probe source and command are in the same document.
* Upstream: reported independently as nothings/stb#1861 (opened 2025-11-25 by another user); a fix that zero-initializes `palette` is merged into the stb dev branch (issue labelled merged-dev, checked by the operator 2026-10-29). Not yet in a release.
## F-6 (Rust shim, open): 2.00x peak RSS vs the core on large JPEGs

* Where: the C-ABI shim on the two large JPEG fuzz artifacts (16952x21072 comp3 req_comp=4; 61701x15105 comp1).
* Measurement: core 1365.5 MiB, shim 2728.1 MiB (2.00x); core 891.6 MiB, shim 1780.4 MiB (2.00x). Both are under the
  6 GB cap; no shim OOM at this size.
* Confirms red-team #3 (shim memory overhead).
* Open; not fixed. Evidence: evidence/stb_image/FUZZ_A8B.md and fuzz_a8b_measurements.json.

## Note (not a Rust bug): zlib with `initial_size == 0` hangs the upstream C
`stbi_zlib_decode_malloc_guesssize_headerflag(..., initial_size=0, ...)` loops forever in `stbi__zexpand` (`limit *= 2` on 0) when the output is non-empty. The Rust core deliberately starts from 1 instead (documented in `zlib.rs`). The differential generators only send `initial_size == 0` for streams that decode to nothing; the Rust-only deliberate-fix path (mutant `zlib.rs:264`) therefore cannot be differentially tested.
2026-10-26: an stb maintainer (rygorous) commented on #2012 that a fix is in the stb dev branch, not yet released. [reported by operator from GitHub notification email]

## Red team #1 summary
Full table with responses in REVIEW.md (phase 2 section). Proved and fixed: anticheat oracle check (finding 4), A2 number correction (3). Fixed in p3-t1-redteam: swallowed thread panics (8), `c_uninit` fail-open (9), hard-coded `translated()` (10); the full suite passes on the unmutated tree afterwards (evidence/stb_image/p3_baseline_t1.log). Open: fuzz duration/OOM artifacts (7; Phase 3 T2), criterion 8 RLIMIT not implemented (12), bench panic=abort label (11).
