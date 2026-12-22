# A6f: the triage's kill vectors and generators, applied and re-measured (2026-10-15)

Pre-registered in `BENCHMARK.md` A6f (commit `f129525`) **before** the harness change. Steps 1-2 (vectors + generators) landed in `a199401` with the verification note `d495fab`; step 3 (the differential) in `f4d0cbb`; step 4 (this re-run) in `5d1d42e`.

## Headline 1: the new inputs produced no divergence

The point of steps 1-2 was to drive header and JPEG paths the harness had never reached - the class of input where F-3 lived. On the unmutated tree, with the new generators wired in:

* the full `diff_smoke` suite passes, **14 tests, 262.61 s**;
* **`header_fixed_vectors_match_c`: 556 comparisons, 0 divergences** (the 45 A6c triage vectors + the JPEG kill vector, through `info`/`is16`/`is_hdr` in four input configurations);
* **`jpeg_prefixes_match_c`: 97,940 comparisons, 0 divergences** (every prefix of the small-corpus JPEGs, the G-A class);
* the four pre-existing differential groups (corpus, truncation sweep, zlib, generated+mutated) also report **0 divergences and 0 Rust panics** - `evidence/stb_image/diff_run.jsonl`, 45 captured report lines.

Zero is the answer to the question that mattered: these new inputs found **no C-vs-Rust divergence**. It is not a proof of equivalence - it is a negative result over a much larger input class than before - but it is the finding that would have outranked any score, and it is reported first here because of that.

## Headline 2: the re-run

**109 survivors tested in 2 h: 66 caught, 41 missed, 2 timeouts, 0 unviable, 0 compiler crashes.**

Command: `CARGO_INCREMENTAL=0 TMPDIR=~/.cache/verimun-a6f-scratch cargo mutants -p stb_image-core --test-package stb_image-harness --test-package stb_image-core --profile fastcheck -j 2 --timeout-multiplier 6 --minimum-test-timeout 730 --build-timeout 900 --re "$(cat evidence/stb_image/a6f_re.txt)" -o evidence/stb_image/mutants_run_a6f`. Selection = the 109 names in `evidence/stb_image/a6f_survivors.txt`, validated with `cargo mutants --list` first (set identical). Two hours rather than the estimated four to five, because a killed mutant now fails early instead of running the whole suite.

### The arithmetic, with the two rows it depends on

`caught` moves 1,235 -> 1,299 only if the two A6b `caught` rows that A6e found to be false are counted out and then re-tested here: `targets/stb_image/core/src/info.rs:427:39: replace - with + in hdr_gettoken` and the same location `replace - with /`. Both were `caught` in A6b; A6e re-tested them and both came back MISSED (1,235 -> 1,233 caught); both were therefore in the 109 re-tested here, and both came back MISSED again. So **1,233 + 66 = 1,299**. Those two rows are among the 41 misses below, not among the kills.

### 427:39 is closed explicitly

The A6b `caught` record for `info.rs:427:39: replace - with +` failed only on test-time thread-spawn errors (`failed to spawn thread: ... Resource temporarily unavailable`), with no semantic detection in its log. A6e re-tested it in a clean environment (MISSED), and A6f re-tested it again as one of the 109 (MISSED). **That `caught` was false.** The same applies to its sibling `replace - with /`, which had been a positive control on the strength of its log and was also false. No further re-test is needed to close this question.

## What the 41 remaining misses are

* **20 are unconfirmed equivalent (E)** - our code-reading classification, not a measurement: `info.rs` 30:29, 31:29, 34:31, 35:31, 114:37 (`-=` and `*=`), 154:9, 392:17 (`==` and `>=`), 395:17 (`==` and `>=`); `jpeg.rs` 368:22 (`==`, `>=`), 371:22, 589:27, 605:27, 636:27, 714:27, 773:35, 907:31.
* **21 were triaged** (`TRIAGE_A6F.md`, commit `14601bf`): **10 real gaps with executed kill vectors and reproduced kills**, **1 equivalent (unreachable)**, **2 separable only through a multi-gigabyte allocation**, **8 whose mutation only resizes a throwaway capacity probe**. Every one of the 10 kills was reproduced by applying the mutant token change to a scratch copy, rebuilding and re-running - measured, not predicted from reading.
* The 10: `info.rs:427:39` (`+` and `/`), `455:67`, `536:18` twice, `536:30`, `536:67` three times, and `jpeg.rs:571:21`. The input classes they name, ranked: **PNM width/height at the 32-bit parse boundary** (6 kills, including the position off-by-one where the C consumes one byte more and the next `hdr_test` sees `#?RADIANCE` instead of `?RADIANCE`), **an HDR header line at the 1023-byte token limit on the `-Y` line** (2), **HDR numbers outside C `long`** (1), and **a JPEG Huffman table containing a 16-bit code** (1 - the prefix sweep alone does not kill it).
* **`jpeg.rs:572:20` is a correction to A6d.** The line is the `k > code_bits` guard, not the `k == 17` return, and it is unreachable: every `huff_decode` call site is preceded by a `grow_buffer` that leaves `k <= code_bits`. A6d's `jam_dc16_code_not_found.bin` therefore separates nothing and is kept as a control.
* Caveats recorded in `TRIAGE_A6F.md`: the mutant side is a hand-applied copy of the cargo-mutants edit (no mutation campaign was run, per the lock), memory mode only was probed, and the E/G/C arguments for the non-K rows are code-reading arguments as in A6c and A6d.

## Nine more equivalent calls disproven

The new tests **killed 9 mutants the triage had classified E** (impossible to kill): `jpeg.rs` 95:9, 98:21 (`>` and `<=`), 101:34, 109:53, 112:25, 292:27, 620:27 (`<=`), 662:31. With the earlier spot-check kill of 98:21 (`< ==`), **10 of this project's 30 equivalent classifications are disproven** - a one-in-three error rate on classification by code reading. That rate is itself a result: it is the strongest argument for treating the remaining 20 as **unconfirmed**, and for not leading with any equivalent-adjusted score.

## Corrected A6-family picture (post-A6f revision)

| component | count |
|---|---|
| caught (A6 1,227 + A6b 4 + A6c 2 + A6f 66) | **1,299** |
| missed | **41** (20 unconfirmed equivalent + 21 real) |
| hangs counted as caught | **10** (8 + `info.rs:429:33`, `info.rs:445:11`) |
| excluded - genuinely non-compiling | 30 |
| excluded - A6-era unviable, never re-tested (checked for compiler-crash markers: none) | 102 |
| unresolved | 0 |

**Raw scores (the ones to lead with):**

* **96.96 %** with hangs counted as caught: 1,309 / 1,350
* **96.94 %** with hangs excluded: 1,299 / 1,340
* **96.22 %** with hangs counted as missed: 1,299 / 1,350

**Hardened, not blind.** Without the A6f tests the same measurement was **91.93 %** (1,241 / 1,350, hangs caught; 91.88 % hangs excluded, 91.33 % hangs missed). The move from 91.93 % to 96.96 % measures tests written by looking at these exact survivors - the correct way to use mutation testing, but not a blind score, and it should always be quoted as a pair.

**Only if the unconfirmed equivalence calls hold:** 98.42 % (1,309/1,330), 98.41 % (1,299/1,320), 97.67 % (1,299/1,330). Every one of those carries the ten-in-thirty error rate above, so they are conditional, not headline figures.

## Machine-readable block (read by `tools/readme_gen.py`; the README row is generated from this, never hand-edited)

```json
{
 "registered_total": 1482,
 "unviable_a6_original": 102,
 "caught": 1299,
 "missed": 41,
 "hangs": 10,
 "excluded": 30,
 "unresolved": 0,
 "equivalents_unconfirmed": 20,
 "equivalents_disproven": 10,
 "equivalents_calls": 30,
 "triage_a6f": {
  "killable": 10,
  "equivalent": 1,
  "multigb": 2,
  "no_observable": 8,
  "vectors": 9,
  "kills_reproduced": 10
 },
 "scores": {
  "hangs_caught": 96.96,
  "hangs_excluded": 96.94,
  "hangs_missed": 96.22
 },
 "equivalents_out": {
  "hangs_caught": 98.42,
  "hangs_excluded": 98.41,
  "hangs_missed": 97.67
 },
 "blind_before": {
  "hangs_caught": 91.93,
  "hangs_excluded": 91.88,
  "hangs_missed": 91.33
 },
 "readme_sentence": "1,482 mutants registered: 1,380 scored (1,299 caught, 41 missed, 10 hangs counted as caught, 30 non-compiling excluded, 0 unresolved) plus the 102 A6-era unviable, checked for compiler-crash markers and excluded from every denominator. Raw scores: 96.96 % (hangs caught), 96.94 % (hangs excluded), 96.22 % (hangs as missed). Hardened, not blind: without the A6f tests the same measurement was 91.93 %, so the jump measures tests written against the known survivors, not a blind score. Of the 41 misses, 10 now have executed kill vectors whose kills were reproduced (PNM 32-bit parse boundaries, HDR tokens at the 1023-byte limit on the -Y line, HDR numbers outside C long, and a 16-bit JPEG Huffman code); 8 differ only in a throwaway capacity probe, 2 need a multi-gigabyte allocation to show anything, and 1 is unreachable, so its earlier kill vector separates nothing. If the unconfirmed equivalence calls hold, the raw figures become 98.42 / 98.41 / 97.67 %. Details: evidence/stb_image/MUTATION_A6f.md."
}
```

**Run-mechanism notice:** the long runs in this document were launched as `systemd-run --user` transient units before that mechanism was approved (and it was later rejected). Operator ruling 2026-10-16: no re-run, notice only. See `evidence/stb_image/RUN_MECHANISM_NOTICE.md`.
