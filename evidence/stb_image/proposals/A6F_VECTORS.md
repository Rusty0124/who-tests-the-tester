# A6f triage: the vectors and the C outcome of each (executed)

Status: **triage, read-only.**  Nothing under `targets/`, `verimun-diff/` or `tools/` was edited; the A6f
measurement (`5d1d42e`) is untouched.  All test work happened in `~/.cache/triage21/`.

Generator: `a6f_vectors.py` (pure byte construction, no harness code).  C oracle: `a6f_c_oracle.c`
(upstream `stb_image.h` only, `cc -O2 -fwrapv -DSTBI_NO_SIMD`).  Raw output of every C run:
`a6f_vectors_c_oracle.txt`.  sha256 of every file: `a6f_vectors.sha256`.  The **unmutated** Rust core
(memory mode, overflow-checks on) on the same files: `a6f_vectors_rust_unmutated.txt` - it agrees with the C
on family / info_ret / x / y / comp and, for the JPEGs, on load_ret / pixel hash.  (The one field that differs,
info_reason, is the C failure-reason side channel, which is global in the C and per-call in the Rust; it is not
compared for a successful call.)

| vector | bytes | C outcome (executed) | mutant it separates (verified) |
|---|---|---|---|
| H07_hdr_y_neg_overflow.bin | 73 | fam=7 ret=1 x=4 y=0 comp=3; load 4x0 | info.rs:455:67 `+ -> *` |
| H08_hdr_token_len1024.bin | 1068 | fam=7 ret=1 x=1 y=8 comp=3. The -Y line is 1024 bytes: the C keeps 1023, so `+X 16` is cut to `+X 1` and x=1 | info.rs:427:39 `- -> +` and `- -> /` |
| N01_pnm_x_eq_214748364.bin | 27 | fam=6 ret=1 x=214748364 y=4 comp=3 (load: "too large") | 536:18 `> -> ==`, `> -> >=`; 536:67 `> -> <` |
| N02_pnm_x_gt_214748364.bin | 27 | fam=6 ret=0 x=0 comp=3 reason="unknown image type" (load: "invalid width") | 536:30 `\|\| -> &&` |
| N03_pnm_x_overflow_panic.bin | 28 | fam=6 ret=0 x=0 comp=3 | 536:67 `> -> ==`, plus 536:30 and 536:67 `> -> <` - **kill by panic** |
| N04_pnm_then_hdr_shift.bin | 66 | fam=6 ret=0 x=0 comp=3 reason="unknown image type" | 536:67 `> -> ==` and `> -> >=` |
| J00_control_dc1_1x1.bin | 141 | fam=5 ret=1 x=1 y=1 comp=1; load 1x1, hash 44bcabd473cc1e19 | control |
| J02_dc16_k_eq_codebits.bin | 142 | fam=5; load 1x1, same hash (a 16-bit code decodes because exactly 16 bits are valid) | jpeg.rs:571:21 `> -> >=` |
| J03_dc16_code_not_found.bin | 141 | fam=5; load **fails**, "bad huffman code" (the 16-bit window matches no code) | none - 572:20 is E, see TRIAGE_A6F.md |

N03 is generated into the same directory as the rest but was moved to a sibling directory for the scratch
verification only, so that a probe run records every other vector before the panic aborts the process.

## Why each vector separates its mutant

* H07 - the C strtol saturates to LONG_MIN, so (int)LONG_MIN == 0 becomes y=0.  The unmutated Rust caps the
  accumulator at i64::MAX + 1 and negates, which also lands on i64::MIN -> y=0.  The mutant caps at i64::MAX,
  negates to i64::MIN + 1, and the i32 cast gives 1.
* H08 - hdr_gettoken flushes the rest of the line once the token reaches HDR_BUFLEN - 1 = 1023 bytes.  The C
  token is "-Y 8 ... +X 1" (x=1).  Both mutants compare against 1024/1025 instead, so the token keeps the final
  "6" and x=16.
* N01 - width exactly 214748364 followed by a space: the C test is value > 214748364 (false) or
  (value == 214748364 and the char after it is above '7') - a space is not, so the C accepts.  `> -> ==` and
  `> -> >=` fire on the equality; `> -> <` fires because a space is below '7' in the signed byte compare.
* N02 - width 214748365 never equals 214748364, so the mutants that only test equality never error, and
  `\|\| -> &&` conjoins the two halves into a test that is never true (the two comparisons are mutually
  exclusive).  The C errors.
* N03 - width 2147483648: value == 214748364 and the next digit is '8'.  The C errors at once.  A mutant that
  drops the > '7' test keeps multiplying; 214748364 * 10 + 8 overflows i32 and the mutation profile
  (fastcheck) has overflow checks on, so the Rust panics - which the harness records as a divergence
  (rust_panic), the same mechanism that killed info.rs:445:11 in A6c.
* N04 - the same equality step, but the two parsers stop one byte apart: the C consumes the byte after the '7'
  (the '#' of the appended #?RADIANCE line) before it errors, the mutants stop at the '7'.  After pnm_info
  fails with x == 0 neither side rewinds, so hdr_test then reads "#?RADIANCE" in the mutant and "?RADIANCE" in
  the C: the mutant re-enters the file as HDR and hdr_info succeeds (x=3, y=2, comp=3, ret 1); the C falls
  through to "unknown image type" (ret 0).  The whole difference is one byte of stream position, which is why
  a generator that never emits a 9-digit width cannot reach it.
* J02 - a DHT with a single 16-bit code, and an entropy stream cut by the EOI marker after exactly two zero
  bytes: the top-up stops with code_bits == 16 and the code length k == 16, so the C's "if (k > code_bits)" is
  false and the symbol decodes.  `> -> >=` turns it into a rejection.
