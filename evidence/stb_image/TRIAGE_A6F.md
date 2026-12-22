# A6f MISSED triage - the 21 non-equivalent survivors (2026-10-15)

Scope: the 21 misses of the A6f re-run that MUTATION_A6f.md lists as **non-equivalent** (the other 20 misses
are the unconfirmed-equivalent entries and are not in scope).  Source:
evidence/stb_image/mutants_run_a6f/mutants.out/missed.txt, minus the 20 E entries.

Measured tree: commit `5d1d42e` (`MEASUREMENT_LOCK` on), plus the `87e34fc` write-up commit; no file under
`targets/`, `verimun-diff/`, `tools/` or `BENCHMARK.md` was touched and no threshold was changed.  No
`cargo mutants` run was started.  All test work is in `~/.cache/triage21/`.

Method (as A6c/A6d, plus one step): read the mutated line, its callers and the matching C in
upstream/stb_image.h; build a concrete input; **execute** it against the upstream C oracle
(`proposals/a6f_c_oracle.c`, `cc -O2 -fwrapv -DSTBI_NO_SIMD`, raw output in
`proposals/a6f_vectors_c_oracle.txt`); then, unlike A6c/A6d, **apply the mutant's token change by hand to a
scratch copy** of core/src, rebuild and re-run the vectors (`proposals/a6f_mutants_log.txt`), so every
"killed" below is measured, not predicted.  The unmutated Rust core on the same vectors agrees with the C
(`proposals/a6f_vectors_rust_unmutated.txt`), which is what makes the vectors usable in the harness.

## Counts

| class | n | meaning |
|---|---|---|
| K | 10 | real gap, killed by a vector (9 header + 1 JPEG) |
| E | 1 | equivalent in this crate, with an unreachability argument |
| G | 2 | separable only through a multi-gigabyte allocation outcome |
| C | 8 | the mutation only resizes a throwaway capacity probe |
| total | 21 | |

Every K has a concrete vector, executed against the C, and the kill was reproduced.  Nothing was left without
a vector except the 11 non-K rows, and for those the argument is given per row.

## Per-mutant table

Vector names are in `proposals/A6F_VECTORS.md`; the C outcome of each vector is in
`proposals/a6f_vectors_c_oracle.txt`; the mutant-side measurement in `proposals/a6f_mutants_log.txt`.

| # | mutant | class | why the C and the mutant differ, and the vector |
|---|---|---|---|
| 1 | info.rs:427:39 replace - with + in hdr_gettoken | K | `if buffer.len() == HDR_BUFLEN - 1` is the "flush to end of line at 1023 bytes" trigger.  With 1024/1025 the -Y line keeps one/two more bytes, so a "+X <n>" whose digits straddle 1023 yields x=16 where the C yields x=1.  **H08** (and the A6f H01_line1024/1025 vectors, which the generator only produces *before* the FORMAT line and so cannot see this). |
| 2 | info.rs:427:39 replace - with / in hdr_gettoken | K | same operator, same token length -> same vector.  **H08** |
| 3 | info.rs:455:67 replace + with * in strtol10 | K | the saturating cap becomes i64::MAX instead of i64::MAX + 1; after negation the clamp gives i64::MIN + 1 instead of i64::MIN, and the i32 cast gives y=1 where the C's strtol saturation gives y=0.  **H07** (a -Y value below LONG_MIN). |
| 4 | info.rs:536:18 replace > with == in pnm_getinteger | K | fires on value == 214748364, which the C accepts when the next char is not above '7'.  **N01**; also N02 and N04. |
| 5 | info.rs:536:18 replace > with >= in pnm_getinteger | K | same equality.  **N01** (also N04). |
| 6 | info.rs:536:30 replace `\|\|` with && in pnm_getinteger | K | the two halves (value > 214748364) and (value == 214748364) are mutually exclusive, so the mutant never reports the overflow.  **N02** (x=214748365 accepted where the C rejects), and it panics on **N03**. |
| 7 | info.rs:536:67 replace > with == in pnm_getinteger | K | drops the "next char > '7'" test, so a value of 214748364 followed by '7'/'8'/'9' is not rejected.  **N04** (one byte further on: the C consumes the byte after the '7' and the mutant does not, so the following hdr_test sees a different stream); **N03** kills it by i32 overflow panic. |
| 8 | info.rs:536:67 replace > with < in pnm_getinteger | K | fires when the char after the value is *below* '7' (a space, newline or tab), i.e. on the accept side.  **N01**; panics on N03. |
| 9 | info.rs:536:67 replace > with >= in pnm_getinteger | K | fires only when the next char is exactly '7'; the C then errors on the next digit anyway, so the difference is again only the stream position -> **N04** is the vector (the same one as row 7; without it this row would look equivalent). |
| 10 | jpeg.rs:571:21 replace > with >= in Jpeg::huff_decode | K | with a 16-bit code and exactly 16 valid bits the C's "if k > code_bits" is false and the symbol decodes; `>=` rejects it.  **J02** (a DHT with one 16-bit code, entropy cut by the EOI marker after two zero bytes). |
| 11 | jpeg.rs:572:20 delete - in Jpeg::huff_decode | E | the line is the `if k > code_bits return -1` guard, not the k == 17 return.  It is unreachable: every huff_decode call site is immediately preceded by `if code_bits < 16 grow_buffer()`, and grow_buffer either loops until code_bits > 24 or hits the marker and leaves nomore set (in which case huff_decode's own top-up pads with zeros past 24 again); k <= 17 with k == 17 handled by the previous branch, so k <= code_bits always.  Measured: J00/J02/J03 (including the k == 17 and the k == 16-with-8-valid-bits states) behave identically with the mutant applied. |
| 12 | jpeg.rs:445:17 replace `||` with && in Jpeg::process_frame_header | G | the guard becomes "invalid sizes AND a failing probe", so a valid-but-huge frame skips the graceful "outofmem" and the Rust aborts in the real allocation instead.  Only a > 2 GB allocation that the C also refuses can separate them. |
| 13 | jpeg.rs:445:48 replace * with + | C | the probe becomes w2 + h2 + 15; when the sizes are valid the C's probe (w2*h2 + 15 <= INT_MAX) also succeeds, and when they are invalid the first disjunct still fails, so no output can differ. |
| 14 | jpeg.rs:445:64 replace + with - | C | w2*h2 - 15 vs w2*h2 + 15: same magnitude, same capacity behaviour. |
| 15 | jpeg.rs:445:64 replace + with * | C | the probe becomes 15x the real allocation.  It can only fail where the C's own malloc of the (valid) size would have succeeded - a capacity effect, and under Linux overcommit a 15x reservation of a <= 2 GB buffer normally succeeds anyway.  (A6d also classed this row C.) |
| 16 | jpeg.rs:1437:9 replace `||` with && in jpeg_load | G | as row 12, at the 8-bit output buffer: mad3sizes_valid(n, img_x, img_y, 1) fails for the sizes that matter, and only the C's malloc failure would separate them. |
| 17 | jpeg.rs:1437:28 replace * with / | C | n / img_x * img_y + 1 shrinks the probe. |
| 18 | jpeg.rs:1437:36 replace * with + | C | n * (img_x + img_y) + 1 shrinks the probe. |
| 19 | jpeg.rs:1437:36 replace * with / | C | n * (img_x / img_y) + 1 shrinks the probe (and can even be 1). |
| 20 | jpeg.rs:1437:44 replace + with - | C | n*img_x*img_y - 1 vs + 1: same magnitude. |
| 21 | jpeg.rs:1437:44 replace + with * | C | n*img_x*img_y * 1 is the same value as the unmutated probe minus one byte. |

## Missing input classes, ranked by mutants killed

1. **PNM headers whose width/height/maxval sit at the 32-bit parse boundary** - 6 K (rows 4-9).  The generator
   draws `rng.below(70000)` for every PNM field, so the parser never sees a 9th digit and never reaches any of
   the four comparisons that guard the overflow.  Two shapes are needed, not one: the *accept* side
   (214748364 exactly, then a non-digit - N01) and the *reject* side (214748365, or 214748364 followed by a
   digit - N02/N03), plus the position off-by-one shape (N04, row 9 had no other vector).  This is the single
   largest class in this triage.
2. **HDR header-line length at the 1023-byte token limit, on the -Y line** - 2 K (rows 1-2).  A6f does generate
   1020..=1026-byte lines, but only *before* the FORMAT line, where a longer token can never be observed
   (FORMAT is matched by full-string equality).  The observable case needs the +X/-Y pair of the *resolution*
   line to straddle the boundary.
3. **HDR numbers outside the C long range** - 1 K (row 3).  The C's strtol saturates; the Rust's explicit cap
   only matches it for values beyond i64::MAX on the negative side, which the generator (below(70000)) never
   emits.
4. **JPEG Huffman tables that contain a 16-bit code** - 1 K (row 10).  The A6f prefix test (`jpegprefix`,
   every prefix of the small-corpus JPEGs at step 1) already covers the "stream cut at the marker" half and did
   **not** kill this mutant, because no corpus JPEG has a 16-bit code: the two halves are needed together.
   A6d's G-A claimed the prefix sweep alone would kill 571:21 and 572:20; the A6f measurement settled that
   question, and this triage says why (and adds that 572:20 can never be killed at all).
5. **Nothing worth generating** - the 11 non-K rows: 572:20 is unreachable, and the ten allocation-guard rows
   would measure the machine's memory rather than the translation.

## What this says about the A6f score

The 21 non-equivalent misses are not 21 independent gaps.  Nine of them are one class (the PNM parse
boundary), two are another (the HDR token length), one is the HDR saturation cap, one is the 16-bit Huffman
code, one is unreachable (E) and ten are capacity artefacts.  Hand-built vectors kill 10 of the 21 today, and
the A6f report's own framing - "a precise map of what the generators still cannot reach" - is confirmed: the
generators cannot reach an exact 9/10-digit decimal field, an exact token length on the *parsing* line, or a
deliberately long Huffman code.  All three are cheap fixed vectors, not generator work; generator changes are
only needed so the *neighbours* of the mutated operators get caught too (`A6F_GENERATORS.md`, G-2/G-3/G-4).

Two corrections to the A6 family:

* `jpeg.rs:572:20` was classed **K** by TRIAGE_A6D_JPEG.md on the assumption that it is the k == 17
  "code not found" return.  It is the `k > code_bits` return, and that guard is unreachable (argument above,
  measurement in `A6F_MUTANT_CHECKS.md`).  It is **E**.  A6d's proposed vector
  (`jam_dc16_code_not_found.bin` = J03) therefore separates nothing.
* The "position off-by-one" shape (N04) is new: an input can separate two parsers that both *fail*, purely by
  the number of bytes they consumed before failing, when the failure does not rewind and the next format test
  is sensitive to that position.  It is what makes 536:67 `> -> >=` killable at all, and it is the same
  mechanism as the callback-mode src_pos class A6c used (TRIAGE_A6C.md row 38).

## Limits

* The mutant side is a hand-applied copy of the cargo-mutants token change, run against a scratch build of
  core/src; it is the same edit cargo-mutants makes, but it is not a cargo-mutants run (the lock and the task
  forbid one), so it carries no cargo-mutants exit code.
* Only memory mode was probed.  Rows 1-10 are separated in memory mode, so the 6 callback configurations of
  the harness's `header_fixed` are extra coverage rather than the mechanism - except that 536:67 `> -> >=`
  would also be separable by src_pos alone (the C pulls one more byte), which I did not measure.
* The E/G/C arguments for rows 11-21 are code-reading arguments, as in A6c and A6d, with the executed C facts
  where they apply (the frame-dimension limits through `jam_dims_65535.bin` in A6d, `mad2sizes_valid` /
  `stbi__malloc_mad2` in the C).
* The C oracle is the plain `-O2 -fwrapv -DSTBI_NO_SIMD` build, the one a6c_vectors_c_oracle.txt used; the
  harness's own judge is the sanitized build.  The unmutated Rust agrees with this oracle on all nine vectors.

## Verification

* Class table: 21 rows = K 10 + E 1 + G 2 + C 8.
* Every K row names a vector; every vector's C outcome is in `proposals/a6f_vectors_c_oracle.txt` with the
  sha256 of the input in `proposals/a6f_vectors.sha256`.
* Every "killed" is reproduced: `proposals/a6f_mutants_log.txt` has, per mutant, the exact applied change,
  a successful build and the diff against the unmutated vector run.
* `git status` shows no modification under `targets/` (this work added files under
  `evidence/stb_image/` only).
* The measured tree was not rebuilt, not edited and not re-measured.

Evidence paths:

* evidence/stb_image/TRIAGE_A6F.md (this report)
* evidence/stb_image/proposals/A6F_VECTORS.md
* evidence/stb_image/proposals/A6F_GENERATORS.md
* evidence/stb_image/proposals/A6F_MUTANT_CHECKS.md
* evidence/stb_image/proposals/a6f_vectors.py, a6f_vectors.sha256, a6f_vectors_c_oracle.txt
* evidence/stb_image/proposals/a6f_c_oracle.c
* evidence/stb_image/proposals/a6f_vectors_rust_unmutated.txt
* evidence/stb_image/proposals/a6f_rust_probe.rs, a6f_mutant_check.sh, a6f_mutate.py, a6f_mutants_log.txt
