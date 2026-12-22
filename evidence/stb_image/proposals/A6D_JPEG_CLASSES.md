# A6d JPEG triage: per-mutant class table (35 rows)

Source: evidence/stb_image/mutants_run_a6d/mutants.out/missed.txt, the jpeg.rs lines only (35 of the 43 A6d
misses; the other 8 are info.rs and are covered by TRIAGE_A6C.md / the open hang list).

Owner report: evidence/stb_image/TRIAGE_A6D_JPEG.md.  Vectors: proposals/A6D_JPEG_VECTORS.md.
Generators for the missing input classes: proposals/A6D_JPEG_GENERATORS.md.
Executed C outcomes: proposals/a6d_vectors_c_oracle.txt (built by proposals/a6d_vectors.py +
proposals/a6d_c_oracle.c).

Classes: K = real gap with a concrete kill vector; E = equivalent in this crate; G = needs a huge/hostile
input; C = capacity-only (reserved memory changes, output does not); D = unreachable through the public API.

Line references are targets/stb_image/core/src/jpeg.rs at commit 9721fc8 (the tree A6d measured; jpeg.rs is
unchanged since 9a4db48, so A6/A6d line numbers agree).

| # | mutant | class | why (checkable argument) | kill vector |
|---|---|---|---|---|
| 1 | 95:9 replace Huffman::build_fast_ac with () | E | fast_ac stays all-zero, so the AC fast path (666, 777: if r != 0) is never taken; the slow path (680-699) decodes the same symbol from the same table and consumes the same bits.  fast_ac is a pure accelerator: the only writers are build_fast_ac and the only readers are those two branches. | - |
| 2 | 98:21 replace < with == in Huffman::build_fast_ac | E | The body now runs only for entries with fast == 255, and an entry needs size[255] + (values[255] & 15) <= 9.  values[255] is written only by the DHT loop, i.e. only when a table declares n == 256 symbols; in any such table symbol 255 has a code of >= 9 bits (256 symbols cannot all have codes <= 8 bits: that needs count[7] == 256, impossible for a byte count).  So size[255] >= 9 and the sum is >= 10 > 9: no entry is ever produced, the table stays zero, and the slow path decodes identically. | - |
| 3 | 98:21 replace < with > in Huffman::build_fast_ac | E | fast is [u8; 512], so fast > 255 is false for every element: the loop body never executes and fast_ac stays all-zero -> as row 1. | - |
| 4 | 98:21 replace < with <= in Huffman::build_fast_ac | E | The entries with fast < 255 are computed exactly as the C computes them; the extra fast == 255 iterations need the same impossible condition as row 2 (size[255] + magbits <= 9) -> no entry. | - |
| 5 | 101:34 replace & with \| in Huffman::build_fast_ac | E | magbits = rs \| 15 is >= 15, and line 103 requires len + magbits <= 9 with len >= 1 -> never true -> no entries -> as row 1. | - |
| 6 | 109:53 replace << with >> in Huffman::build_fast_ac | E | Inside the k < m sign-extension branch the addend becomes (!0u32 >> magbits) + 1 >= 2^24 (magbits <= 8 here), which is outside the -128..=127 gate at 112: those entries are dropped, not corrupted.  Every surviving entry is computed exactly as the C computes it; a dropped entry only means the slow path decodes it. | - |
| 7 | 112:25 delete - in Huffman::build_fast_ac | E | (-128..=127) becomes (128..=127), an empty range: no entry ever passes the gate -> table all-zero -> as row 1. | - |
| 8 | 279:26 replace > with >= in Jpeg::process_marker | K | The C accepts a DHT whose 16 counts sum to exactly 256 (upstream: if (n > 256) return err); such a table is legal and the Rust build() accepts it too (k reaches 256, the k >= 257 guard is not hit).  The mutant rejects it with "bad DHT header" before consuming the symbols.  Divergence: info/load ret 1 (C) vs 0 (mutant). | V-D2 jam_dht_n256.bin |
| 9 | 292:27 replace != with == in Jpeg::process_marker | E | fast_ac[th] is only ever filled from huff_ac[th] (293-294).  If that table has not been built yet its values/size arrays are all zero -> magbits == 0 -> no entries; if it has been built the entries are the correct ones for the table the decoder actually reads.  The mutant therefore leaves fast_ac either correct or zero, never wrong: the fast path is either right or not taken. | - |
| 10 | 305:18 replace < with <= in Jpeg::process_marker | K | An APPn/COM segment with a length field of exactly 2 (no payload) is legal; the C accepts it and continues (executed: jam_app0_len2.bin loads).  The mutant fails with "bad APP len" (or, if it is the first marker, jpeg_test no longer reports the jpeg family at all). | V-D1 jam_app0_len2.bin |
| 11 | 368:22 replace > with == in Jpeg::process_frame_header | E | img_y comes from ctx.get16be (0..=65535) while MAX_DIMENSIONS = 1 << 24 = 16777216, so both > and == are false for every reachable value; the C's > is false too.  Dead guard on both sides. | - |
| 12 | 368:22 replace > with >= in Jpeg::process_frame_header | E | as row 11 (>= is also false for every value the 16-bit field can carry). | - |
| 13 | 371:22 replace > with == in Jpeg::process_frame_header | E | as row 11, for img_x. | - |
| 14 | 445:17 replace \|\| with && in Jpeg::process_frame_header | G | The out-of-memory branch now fires only when mad2sizes_valid fails AND the probe allocation fails.  Proceeding when mad2sizes_valid(w2,h2,15) is false means allocating w2*h2 >= INT_MAX bytes (>= 2 GB) at 449: needs a multi-gigabyte declared image (and a machine where that allocation succeeds), i.e. the G class. | V-D7 (declared-size class) |
| 15 | 445:48 replace * with + in Jpeg::process_frame_header | C | The mutated expression is only the argument of the try_vec probe: w2+h2+15 instead of w2*h2+15.  It reserves different memory and is immediately dropped; the decoded output is unchanged for every input the guard lets through.  Only an allocation-failure boundary could observe it. | V-D7 (declared-size class) |
| 16 | 445:64 replace + with - in Jpeg::process_frame_header | C | as row 15: the probe is 30 bytes smaller; output unchanged. | V-D7 |
| 17 | 445:64 replace + with * in Jpeg::process_frame_header | C | as row 15: the probe size changes; output unchanged. | V-D7 |
| 18 | 571:21 replace > with >= in Jpeg::huff_decode | K | Differs exactly when k == code_bits.  k (10..=16) is the code length found by the maxcode walk; code_bits is the valid-bit count, normally >= 16, but a top-up that runs into a marker returns with the count unchanged (grow_buffer 516-520), so 16 valid bits with a 16-bit code is reachable: the C consumes the 16 bits and returns the symbol (executed: jam_dc16_k_eq_codebits.bin loads, hash 44bcabd4...), the mutant returns -1 -> "bad huffman code". | V-D5 jam_dc16_k_eq_codebits.bin |
| 19 | 572:20 delete - in Jpeg::huff_decode | K | The k == 17 "code not found" path now returns 1 instead of -1.  Both call sites accept a non-negative symbol (640: 0..=15 passes for 1; 682: rs < 0 fails only for negatives), so the mutant keeps decoding where the C fails.  Reachable with a Huffman table that leaves a gap in the 16-bit code space (executed: jam_dc16_code_not_found.bin, C load ret 0 "bad huffman code"). | V-D4 jam_dc16_code_not_found.bin |
| 20 | 589:27 replace < with <= in Jpeg::extend_receive | E | Differs only at code_bits == n, where the extra grow_buffer appends bytes below the already valid bits (code_buffer \|= b << (24 - code_bits), 523) and leaves the top code_bits bits untouched; the same n bits are then consumed and returned.  A prefetch, not a decode change. | - |
| 21 | 605:27 replace < with <= in Jpeg::get_bits | E | as row 20 (same guard shape, same prefetch argument). | - |
| 22 | 620:27 replace < with == in Jpeg::get_bit | K | Differs at code_bits == 0: the mutant returns false without growing and then stays stuck for the rest of the scan, while the C grows and returns the real bit.  Reachable in the AC-refinement path (824-831, 855, 867), where refine() calls get_bit back to back with no Huffman decode in between: a run of >= 32 refinements drains a buffer of at most 32 valid bits to exactly 0.  Executed C side: jam_prog_refine_drain.bin decodes and shows 32 such refinements in one block (hash differs from the DC-only control). | V-D6 jam_prog_refine_drain.bin |
| 23 | 620:27 replace < with <= in Jpeg::get_bit | E | Differs only at code_bits == 1, where the extra grow only prefetches (as row 20). | - |
| 24 | 636:27 replace < with == in Jpeg::decode_block | E | Differs at code_bits == 16 (prefetch, no negative shift count) and is otherwise identical to the C, because the very next call, huff_decode (543), tests the same condition if self.code_bits < 16 and grows the buffer itself: the top-up that the mutated guard skips is performed one line later under the identical test. | - |
| 25 | 662:31 replace < with <= in Jpeg::decode_block | E | Differs only at code_bits == 16, where the extra grow shifts by 8 and only prefetches -> as row 20. | - |
| 26 | 714:27 replace < with <= in Jpeg::decode_block_prog_dc | E | as row 20. | - |
| 27 | 773:35 replace < with <= in Jpeg::decode_block_prog_ac | E | as row 20. | - |
| 28 | 907:31 replace < with <= in Jpeg::restart_stop | E | Differs only at code_bits == 24, where the extra grow shifts by 0 and only prefetches; the marker read by the same function is not affected because the same bytes are read in the same order. | - |
| 29 | 1100:35 replace > with >= in Jpeg::process_scan_header | K | succ_high == 13 is legal (the C tests > 13) and is reachable from any SOS (aa >> 4, 0..=15).  The generator only emits succ_high <= 3, so the harness never sees it.  Executed C side: jam_prog_succ13.bin loads, and its hash differs from the DC-only control, i.e. the ah = 13 refinement ran. | V-D3 jam_prog_succ13.bin |
| 30 | 1437:9 replace \|\| with && in jpeg_load | G | as row 14: the "outofmem" branch now needs mad3sizes_valid(n,img_x,img_y,1) to fail AND the probe to fail.  Proceeding when the validity check fails means allocating n*img_x*img_y > INT_MAX bytes at 1441: multi-gigabyte input. | V-D7 |
| 31 | 1437:28 replace * with / in jpeg_load | C | Probe argument only: n / img_x * img_y + 1 instead of n * img_x * img_y + 1.  The real allocation at 1441 is untouched, so the output is unchanged. | V-D7 |
| 32 | 1437:36 replace * with + in jpeg_load | C | as row 31. | V-D7 |
| 33 | 1437:36 replace * with / in jpeg_load | C | as row 31. | V-D7 |
| 34 | 1437:44 replace + with - in jpeg_load | C | as row 31 (off-by-two in the probe size). | V-D7 |
| 35 | 1437:44 replace + with * in jpeg_load | C | as row 31 (probe size changes; output unchanged). | V-D7 |

## Counts by class

| class | n | mutants |
|---|---|---|
| K | 6 | 279:26 >=, 305:18 <=, 571:21 >=, 572:20 delete -, 620:27 ==, 1100:35 >= |
| E | 19 | 95:9, 98:21 (x3), 101:34, 109:53, 112:25, 292:27, 368:22 (x2), 371:22, 589:27, 605:27, 620:27 <=, 636:27, 662:31, 714:27, 773:35, 907:31 |
| G | 2 | 445:17, 1437:9 |
| C | 8 | 445:48, 445:64 (x2), 1437:28, 1437:36 (x2), 1437:44 (x2) |
| D | 0 | - |
| **total** | **35** | |

Row count check: 6 + 19 + 2 + 8 + 0 = 35.
