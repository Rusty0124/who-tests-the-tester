# A6d JPEG triage: generator proposals for the missing input classes

Proposal only.  Nothing here is applied: the measured tree (targets/stb_image/core/src, harness, tests,
thresholds, BENCHMARK.md) is frozen for A6d, and applying any of this needs a new pre-registered run.
Each item names the harness function to change, the input class it adds, and the mutants it would kill
(vector files that already exist are named; the rest are described precisely enough to generate).

Ranked by mutants killed.

## G-A. Full-resolution JPEG prefix sweep in the mutation test  (2 K: 571:21, 572:20)

Today: harness/tests/diff_smoke.rs, test truncations_match_c runs with SB_TRUNC_JPEG_STEP=40, so the sweep
visits every 40th prefix of each JPEG ("every 40th prefix of each JPEG file (the evidence runs sweep every
prefix)").  A JPEG prefix is exactly the input class where the bit buffer is cut short: the top-up in
grow_buffer then runs into the end-of-data marker and returns with the valid-bit count it had, which is the
only way code_bits can be small at the huff_decode boundary tests.

* Change: in diff_smoke.rs use SB_TRUNC_JPEG_STEP=1 (or a dedicated small-corpus JPEG prefix test with step
  1, if the 40x cost is not acceptable in the mutation profile).
* Kills: 571:21 (k == code_bits, cf. V-D5) and 572:20 (k == 17 returning 1, cf. V-D4).  Both boundary states
  are met far more often by prefixes than by any whole file.
* Cost: the evidence runs already do step 1; in the fast mutation profile this is the expensive item, so a
  corpus subset (the small JPEGs) is the cheaper variant.

## G-B. DHTs that declare all 256 symbols  (1 K: 279:26; also the only route into the fast_ac 255 sentinel)

Today: jpeggen builds Huffman tables from the symbols that the generated scans actually emit, with a reserved
256th code point, so n (= sum of the 16 counts) is always well below 256.

* Change: a table mode that emits counts summing to exactly 256, e.g. 255 symbols of code length 9 plus 1 of
  length 10 (as in V-D2), for DC and/or AC tables, and a scan that uses the resulting codes (the 9-bit symbol 0
  and, for the AC variant, a symbol whose code is longer than 9 bits).
* Kills: 279:26 (> with >=).
* Note: this is also the only way any table can reach size[255] + magbits <= 9 in build_fast_ac (rows 2 and 4
  of the class table stay E without it), and it exercises the size-257 guard in Huffman::build.

## G-C. SOS parameters at the 13 boundary  (1 K: 1100:35)

Today: the generator's progressive scans use al = rng.below(4) and refinement passes ah = a+1 <= 3, i.e.
succ_high/succ_low in 0..=3, while jpeg.rs:1097-1101 accepts up to 13.

* Change: a scan-script mode with succ_high and succ_low drawn from {0,1,12,13,14,15} (the 13/14 pair is the
  interesting one: 13 is accepted, 14 and 15 are rejected).
* Kills: 1100:35 (> with >=, cf. V-D3).
* Note: the same mode covers the non-progressive branch at 1109 (succ_high/succ_low != 0) for free.

## G-D. Progressive refinement runs that drain the bit buffer  (1 K: 620:27)

Today: refinement scans are generated per component/band, but a band is usually sparse, so refine()/get_bit
calls are interleaved with Huffman decodes and the buffer never drains to exactly 0.

* Change: a refinement-scan mode that guarantees a run of >= 32 consecutive single-bit reads: a band of >= 32
  positions whose coefficients are all non-zero after the preceding first scans, plus an EOB symbol (r < 15,
  s = 0) so that the block walks the whole band in the eob_run / r = 64 path (jpeg.rs:824-831, 862-876).  The
  first top-up leaves at most 32 valid bits, so such a run necessarily passes through code_bits == 0.
  jam_prog_refine_drain.bin (V-D6) is the 1x1, one-block instance of this class: 32 non-zero coefficients in
  the band, then a refinement scan with an EOB symbol.
* Kills: 620:27 (< with ==).
* Note: the same shape (32 consecutive get_bit calls) also reaches the equality at the DC-refinement call site
  (741) for code_bits == 0.

## G-E. Minimum-length APPn/COM segments  (1 K: 305:18)

Today: the generator's extra_segments emit COM/APP1 with payloads (length 11 and 6); the mutators resize
segment length fields by deltas (+-1, +-2, +-3, ...) so length 2 is possible only by chance, and only for
segments the mutator happens to pick.

* Change: an extra_segments variant that emits FF E0 00 02 (or FF FE 00 02) directly, and a header mutation
  that sets a random APPn/COM length field to exactly 2.
* Kills: 305:18 (< with <=, cf. V-D1).

## G-F. Declared dimensions inside the 2 GB allocation-guard band  (2 G, and the observable edge of 8 C rows)

Today the class is excluded twice: genjpeg uses max_dim = 160, and mutate_jpeg rejects any mutation whose
declared size exceeds 1 << 22 ("keep per-case cost bounded").

* Change: an opt-in mode that declares dimensions just under the STBI_MAX_DIMENSIONS / INT_MAX boundary -
  img_x * img_y * n just above INT_MAX so mad3sizes_valid / mad2sizes_valid fail while the probe allocation
  still succeeds, i.e. w2 * h2 + 15 > 2^31.  jam_dims_65535.bin (V-D7) shows the far end of this band: the C
  header parse accepts it and the loader rejects it with "too large".
* Kills (if the machine can actually allocate 2 GB and the run tolerates the cost): 445:17 and 1437:9 (the
  two guard removals).  This is the only way to observe those two mutants at all; it is a G-class input, not a
  cheap test.
* The 8 capacity-only rows (445:48/64, 1437:28/36/44) are not worth a vector: they only change the size of a
  throwaway probe allocation, so no output can differ.

## G-G. Huffman tables with 16-bit codes

Today: jpeggen's table builder derives code lengths from the frequency histogram and the code-length
adjustment loop; with at most 257 symbols the resulting maximum length is well below 16, so a 16-bit code
almost never appears (a 16-bit code is needed for k == 16 in huff_decode).

* Change: a table mode with counts[15] >= 1 (at least one 16-bit code), used together with G-A so that the
  sweep meets the k == code_bits and k == 17 boundaries.
* Kills: strengthens 571:21 and 572:20 (V-D4/V-D5 are the hand-built instances).

## What is not worth generating

Rows 1-7, 9, 20-21, 23-28 and 11-13 of the class table are E: no input can separate them from the C
(fast_ac bookkeeping that can only produce a correct table or a zero table; prefetch guards that differ only
in an extra top-up below the already valid bits; 16-bit dimension fields against MAX_DIMENSIONS = 1<<24).
A generator change for those would buy nothing - they should stay survivors, and the score should be read
with that in mind.
