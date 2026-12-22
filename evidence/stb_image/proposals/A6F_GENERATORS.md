# A6f triage: harness changes that would kill the remaining K mutants

**Proposal only.**  Nothing here is applied; the measured tree is frozen and any of this needs a new
pre-registered BENCHMARK.md amendment **before** a run (it adds tests and changes the headers stream).
Ranked by mutants killed.  Verification of the kill predictions: `A6F_MUTANT_CHECKS.md`.

## G-1. Extend the fixed-vector differential (8 K, the whole point of this triage)

Kills: 427:39 (x2), 455:67, 536:18 (x2), 536:30, 536:67 (x3 - by value or by panic), 571:21.

* `harness/src/internal.rs`: add the six header vectors (H07, H08, N01, N02, N03, N04) to
  `header_fixed_vectors()`.  They then run through info/is16/is_hdr x {mem, cb [], cb [1], cb [7]} for free.
* `harness/src/driver.rs`, `header_fixed()`: today the *last* vector (the EQUIV_SPOTCHECK JPEG) is the only
  one replayed as a load.  Add the two 16-bit-table JPEGs (J02, J03) and the J00 control - either as the last
  three entries of the vector list or, cleaner, as a named `internal::jpeg_fixed_vectors()` looped through
  OP_LOAD8 x the same four modes, because a 16-bit Huffman code is only observable in a load.
* `harness/tests/diff_smoke.rs`: keep one test (`header_fixed_vectors_match_c`) but raise the
  `min_compared` floor to the new count: 45 + 6 = 51 header vectors x 3 ops x 4 modes = 612, plus
  4 JPEG vectors (J01 + J00/J02/J03) x 4 modes = 16, i.e. **628** (confirm against the run).
* Cost: < 1 s of requests plus 16 JPEG decodes.

## G-2. PNM widths and heights at the 214748364/214748365 boundary

Kills: the neighbours of 536:18/30/67 that the fixed vectors happen not to hit, and it is the only way a random
search can ever reach them.  Harness function: `internal::header_input`, branch `6 =>` (the PNM branch).
Today it emits `P1..P7` followed by two `rng.below(70000)` numbers; nothing above 65535, and the branch is
one of eight, so the parse never sees a 9-digit field.

* Change: draw the type from `P5`/`P6` (only those two reach pnm_getinteger past the identifier test) and draw
  width, height and maxval from
  `[0, 1, 255, 214748363, 214748364, 214748365, 2147483640, 2147483647, 2147483648, 4294967295, <random 9/10-digit>]`,
  with the separator after the width drawn from `" "`, `"\n"`, `"\t"` and a comment line.  Two extra structured
  variants are worth their own branch because they are what separates the operator swaps:
  a width of exactly 214748364 (the accept side) and a width of 214748365 (the reject side).
* Optional, same branch: append the HDR header right after the width (the N04 shape) with probability 1/4 - it
  turns any position off-by-one in the integer parser into a family change instead of an invisible x=0.

## G-3. HDR: the 1023-byte token limit and values outside long

Kills: the neighbours of 427:39 and 455:67.  Harness function: `internal::header_input`, branches `11 =>` and
`0 =>` (both build HDR headers; 0 is the magic-only branch).

* Change (token limit): today the long line is junk ("x" repeated) *before* the FORMAT line, which cannot make
  the truncated token observable - the FORMAT test is an equality against a 22-byte string, so a longer junk
  token is still just junk.  Add a variant whose **-Y line** is drawn at 1020..=1030 bytes with the
  `+X <n>` pair placed so that its digits straddle 1023 (e.g. "-Y <n>" + spaces + "+X <n>", plus the
  "truncated in the middle of the number" form H08 uses).
* Change (strtol saturation): draw the -Y value from `[0, 1, -1, 2147483647, -2147483648, 9223372036854775807,
  -9223372036854775808, 99999999999999999999, -99999999999999999999, <random 20-digit>]`.  Only the values
  outside long separate the saturation cap.

## G-4. JPEG: Huffman tables with 16-bit codes, cut at a marker

Kills: the neighbours of 571:21 (and it is what makes the k == 17 / k == code_bits states common).
Harness functions: `harness/src/jpeggen.rs` `build_table()` / `build()` (the DHT emitter), plus the
`jpegprefix` command in `harness/src/driver.rs`.

* Change: a table mode that forces one long code - counts[15] = 1 with a single symbol, i.e. a 16-bit code -
  for the DC and/or AC table, and an entropy stream that ends right after it.  Today the table builder derives
  code lengths from the emitted symbols and the length-limiting loop, so a 16-bit code essentially never
  appears.
* Why the A6f prefix test was not enough: `jpegprefix` (every prefix of the small-corpus JPEGs, step 1) did
  run and did **not** kill 571:21, because no corpus JPEG has a 16-bit code.  The prefix sweep and the 16-bit
  table are both required - the A6d G-G note is the missing half of its own G-A.
* Do **not** chase 572:20: it is E (its return is unreachable), so any further generator work there is wasted.

## Not worth generating

* `jpeg.rs:572:20` - unreachable guard, see TRIAGE_A6F.md.
* `jpeg.rs:445:17`, `1437:9` (G): only a > 2 GB allocation that the C would also have refused can separate
  them; the C refuses gracefully ("outofmem") where the mutant aborts.
* `jpeg.rs:445:48/64`, `1437:28/36/44` (C): the mutation only resizes a throwaway try_vec probe; the real
  allocation and the output bytes are the same.  A vector would have to make the *C's* malloc fail, i.e. it
  would measure the machine's memory, not the translation.
