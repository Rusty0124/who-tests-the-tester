# A6d JPEG triage: the 35 missed jpeg.rs mutants (2026-10-15)

Scope: the 35 targets/stb_image/core/src/jpeg.rs lines in evidence/stb_image/mutants_run_a6d/mutants.out/missed.txt
(the remaining 8 A6d misses are info.rs; the A6c triage covers that file's earlier misses).
Measured tree: commit 9721fc8.  jpeg.rs itself is unchanged since 9a4db48, so A6 and A6d line numbers agree.

Status of this triage: **read-only**.  No mutant was applied, no file under targets/ was touched, cargo mutants
was not run, and nothing here changes the A6d measurement.  Every C behaviour quoted below was **executed**
against the upstream C (proposals/a6d_vectors_c_oracle.txt); every mutant behaviour is a prediction from
reading the code, exactly as in TRIAGE_A6C.md.

Artifacts: proposals/A6D_JPEG_CLASSES.md (class table, 35 rows), proposals/A6D_JPEG_VECTORS.md (vector list),
proposals/A6D_JPEG_GENERATORS.md (generator proposals), proposals/a6d_vectors.py + proposals/a6d_c_oracle.c +
proposals/a6d_vectors_c_oracle.txt (executed raw output, with sha256 per vector).

## What these 35 are, and why only A6d could see them

They are not new mutants: they are the same locations A6b/A6c recorded as rustc compiler crashes, so no run
ever judged them.  In A6 they were also never judged: A6's per-mutant timeout was 90 s while the unmutated
suite takes ~243 s, so undetected mutants were filed as timeouts (REDTEAM_A6.md withdrew the 100 % claim).
Checked here: **all 35 exact lines appear in evidence/stb_image/mutants_run_a6/mutants.out/timeout.txt** (35 of
35).  A6d re-ran them with a 730 s minimum and they came back as misses: the suite genuinely passes with these
mutations, on the genjpeg differential (1 125 generated/mutated JPEGs x 3 requests) plus the corpus, the
PNG/zlib/internal tests and (thinned) JPEG truncation.  So every one of them is a real survivor, and the question this triage answers is which input
class would have killed each one, and which of them no input can kill.

## Method

1. Read each mutated line and every caller in targets/stb_image/core/src/jpeg.rs; read the matching C in
   targets/stb_image/upstream/stb_image.h (the C's operator form is what cargo-mutants mutates, so this pins
   which side of the boundary each mutant moves).
2. Read the judge: harness/tests/diff_smoke.rs (what cargo mutants runs) and harness/src/driver.rs::genjpeg +
   harness/src/jpeggen.rs, to see which structures the generator and mutators can produce at all.  Notable:
   genjpeg caps max_dim at 160, mutate_jpeg refuses declared sizes above 1 << 22, the progressive scan script
   uses al = below(4) and ah = a+1 <= 3, tables are built from emitted symbols with a reserved code point (so
   n < 256 symbols), and the JPEG truncation sweep in the test is thinned to every 40th prefix
   (SB_TRUNC_JPEG_STEP=40).
3. For every K, build a concrete file (proposals/a6d_vectors.py) and run the upstream C on it with a small
   oracle that reports family, stbi_info and stbi_load (with a pixel hash) - so every "the C accepts/rejects
   this" statement below is executed output, not inference.
4. Classify.  E requires an argument a reviewer can check by reading the code (dead guard, impossible range,
   pure prefetch, accelerator-only table); K requires a named input that provably separates the mutant from
   the C; G is reserved for guards whose only observable difference is a multi-gigabyte allocation; C for
   capacity-only probe arithmetic.

## Result: 6 K, 19 E, 2 G, 8 C

The 6 real gaps (each with a concrete vector, all C sides executed):

| mutant | vector | executed C behaviour | predicted mutant behaviour |
|---|---|---|---|
| 279:26 > with >= | jam_dht_n256.bin | accepts a DHT declaring exactly 256 symbols: info 1, load 1, hash 44bcabd473cc1e19 | "bad DHT header", ret 0 |
| 305:18 < with <= | jam_app0_len2.bin | accepts an APP0 with length field 2: load 1, same hash as the control | "bad APP len", ret 0 |
| 571:21 > with >= | jam_dc16_k_eq_codebits.bin | decodes a 16-bit code read with exactly 16 valid bits (top-up cut by the EOI marker): load 1 | returns -1, "bad huffman code", ret 0 |
| 572:20 delete - | jam_dc16_code_not_found.bin | fails a 16-bit table whose window matches no code: load 0, "bad huffman code" | returns 1, which both call sites accept -> decodes on |
| 620:27 < with == | jam_prog_refine_drain.bin | decodes a refinement scan that walks 32 non-zero coefficients with no Huffman decode in between (load 1, hash 44bd2bd473ccf799) | returns false at code_bits == 0 and stays stuck for the rest of the scan |
| 1100:35 > with >= | jam_prog_succ13.bin | decodes a progressive scan with succ_high = 13 (load 1, hash 44bd24d473ccebb4, different from the DC-only control, so the ah = 13 refinement ran) | "bad SOS", ret 0 |

The 19 E fall into two groups, both mechanical:

* **build_fast_ac / fast_ac bookkeeping (rows 1-7, 9).**  Every one of these mutations can only produce a
  fast-AC table that is either *empty* or *correct*: an empty table simply routes the AC symbols through the
  slow path (jpeg.rs:680-699), which decodes the same symbol with the same bit consumption, and a correct
  table is what the C has.  The two "upstream" entries that could keep the table non-empty are (a) fast == 255
  entries, which need size[255] + (values[255] & 15) <= 9 while values[255] is only ever written for a
  256-symbol DHT and such a table always gives symbol 255 a code of at least 9 bits, and (b) the sign-extension
  branch, where the mutated addend leaves the -128..=127 gate.  Nothing in this group needs a new test.
* **Top-up guards at equality (rows 20-21, 23-28).**  grow_buffer only ever appends bytes *below* the already
  valid bits (code_buffer OR'd with b shifted left by 24 - code_bits), so moving a top-up one call earlier
  cannot change the bits that the fixed code then consumes.  At the mutated equalities the shift count stays in
  range (16 -> 8, 24 -> 0, n -> 24-n), so there is no corruption either.  Row 24 (636:27) is the cleanest case:
  the top-up the mutant skips is performed one line later by huff_decode under the identical condition.
* Rows 11-13 (368/371) are dead guards: img_y/img_x come from a 16-bit field (<= 65535) against
  MAX_DIMENSIONS = 1 << 24, so > , == and >= are all false for every reachable value; executed C side:
  jam_dims_65535.bin is accepted by stbi_info (x = y = 65535).

G and C (10 rows) all live in the allocation guards: 445:17 and 1437:9 only change behaviour when they let a
> 2 GB allocation through, and the eight probe-arithmetic rows (445:48/64, 1437:28/36/44) change the size of a
throwaway try_vec probe and nothing else - the real allocations at 449 / 1441 and the output are untouched.

## Missing input classes, ranked by mutants killed

1. **Bitmap-level JPEG prefixes (truncation at full resolution)** - 2 K (571:21, 572:20), and the enabling
   class for both huff_decode boundary states: only a stream cut short mid-scan makes the top-up run into the
   end marker with a small valid-bit count.  The mutation test thins this sweep to every 40th prefix
   (SB_TRUNC_JPEG_STEP=40); the evidence runs already sweep every prefix.  See proposals/A6D_JPEG_GENERATORS.md
   G-A and vectors V-D4/V-D5.
2. **DHTs that declare all 256 symbols** - 1 K (279:26), plus it is the only way to reach the fast_ac 255
   sentinel paths (keeps rows 2/4 E).  G-B.
3. **Progressive scan parameters at the succ_high/succ_low 13 boundary** - 1 K (1100:35): the generator emits
   ah <= 3, al <= 3 only.  G-C, vector V-D3.
4. **Refinement runs that drain the bit buffer (>= 32 consecutive get_bit calls)** - 1 K (620:27): needs a
   band of >= 32 non-zero coefficients behind an EOB symbol.  G-D, vector V-D6.
5. **Minimum-length APPn/COM segments (length field exactly 2)** - 1 K (305:18).  G-E, vector V-D1.
6. **16-bit Huffman codes** - no K on its own, but it is what makes the equality of class 1 (k == 16) and the
   k == 17 window easy to hit; recommended together with G-A.  G-G.

Not worth generating: the 19 E rows (no input separates them) and the 10 G/C rows (only a multi-gigabyte
allocation could separate the two G rows, and the eight C rows cannot change the output at all).

## Limits of this triage

* No mutant was applied, so each "predicted mutant behaviour" is a code-reading prediction.  The skill's
  stronger route (apply the mutant's diff to a scratch copy and watch the suite fail) was not taken: it needs a
  full rebuild plus the ~250 s suite per mutant and cannot be done without a scratch tree; V-D1..V-D6 were built
  so that this verification is cheap for a follow-up.
* The E arguments for the top-up guards assume the standard stb semantics that a prefetch below the valid bits
  is transparent (grow_buffer 508-528).  The one asymmetry - a top-up that hits a marker sets nomore early - is
  excluded by the same argument because the same bytes are read in the same order; if a future run ever flags
  one of these, start with 662:31 and check the marker/nomore ordering.
* The A6 timeout membership check (35/35) is a grep against
  evidence/stb_image/mutants_run_a6/mutants.out/timeout.txt, not a re-run.

## Verification

* Class table: proposals/A6D_JPEG_CLASSES.md has exactly 35 mutant rows; K 6 + E 19 + G 2 + C 8 + D 0 = 35.
* Every K row names a vector; every vector's C outcome is in proposals/a6d_vectors_c_oracle.txt (raw, with
  sha256).
* git status shows no modification under targets/ (this triage only added files under
  evidence/stb_image/proposals/ and evidence/stb_image/).
* MEASUREMENT_LOCK is off; the measured tree was not rebuilt, not edited and not re-measured here.

## Counts

| class | n |
|---|---|
| K real gap | 6 |
| E equivalent in this crate | 19 |
| G huge/hostile input | 2 |
| D unreachable | 0 |
| C capacity-only | 8 |
| **total** | **35** |

Top missing input classes: (1) full-resolution JPEG prefix truncation - 2 K; (2) 256-symbol DHTs - 1 K;
(3) progressive succ_high/succ_low = 13 - 1 K; (4) buffer-draining refinement runs - 1 K; (5) length-2
APPn/COM segments - 1 K.

Evidence paths:
* evidence/stb_image/TRIAGE_A6D_JPEG.md (this report)
* evidence/stb_image/proposals/A6D_JPEG_CLASSES.md
* evidence/stb_image/proposals/A6D_JPEG_VECTORS.md
* evidence/stb_image/proposals/A6D_JPEG_GENERATORS.md
* evidence/stb_image/proposals/a6d_vectors.py
* evidence/stb_image/proposals/a6d_c_oracle.c
* evidence/stb_image/proposals/a6d_vectors_c_oracle.txt

## Reclassification (2026-10-15 spot-check)

`core/src/jpeg.rs:98:21: replace < with == in Huffman::build_fast_ac` was classed **E** here; it is **K**. `EQUIV_SPOTCHECK.md` section 3 kills it with a 677-byte input that rebuilds AC table 0 (`n = 256` then `n = 255`), leaving `values[255]` stale while the `fast[510]/fast[511]` sentinel remains, so the mutant decodes where the C returns `bad huffman code`.

Corrected class counts for the 35: **K 7, E 18, G 2, C 8**. Two other E calls from this table were attacked and held (`info.rs:30:29`, `info.rs:392:17`).

