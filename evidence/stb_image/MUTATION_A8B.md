# A8b: full-core mutation, run 6b (2026-10-20)

Run 6b is valid. The post-run zero-comparison STOP was a gate false positive, not a bad run.

## Run facts

- Registered: 2,725 mutants; 2,357 caught, 141 missed, 26 timeout, 201 unviable.
- Testable denominator: 2,524 = 2,725 - 201.
- Run dir: evidence/stb_image/mutants_run_a8b/mutants.out.
- Lock: ON for the whole run; no frozen path changed.
- Median per-mutant test time for the 141 missed: 270 s.
- Compiler ICE: 0.

## The STOP was a gate false positive

- 2,324 logs contain a line of the form testname: only N comparisons.
- 0 contain that line without another real failure.
- verimun-diff is fail-fast: the first real failure sets a static FAILED, and the other concurrent tests then abort with only N comparisons. The line is a consequence, not the failure.
- The old gate searched the whole pre-check scratch tree (including MUTATION_A8_INVALID.md and old mutants logs) and matched only the literal only 0. Both were wrong. a8.sh now:
  - captures the pre-check diff_smoke output to precheck-diff-smoke.log and greps only that file;
  - requires test result: ok. 14 passed; 0 failed;
  - stops only when a campaign log has only N comparisons and no other failure.
- Post-run gates that the early STOP skipped now pass: ICE 0; A6f overlap 0 caught, 41/41 still missed.

## Triage

- 167 survivors: 141 missed + 26 timeouts.
- 41 A6f carry-overs: 20 unconfirmed (U), 10 real (K, A6f vectors), 1 equivalent (E), 2 multi-GB (G), 8 untestable at harness scale (C). Earlier calls reused; the 10 prior equivalent calls that were disproven are caught in 6b (checked), so their correction holds.
- 126 new: 100 K, 5 G, 5 E, 15 C, 1 U.
- Headline buckets: 117 real gap (K+G), 6 equivalent (E), 23 untestable at harness scale (C), 21 unconfirmed (U).
- C is its own bucket, not equivalence. Criterion: the mutation changes only a reservation/probe size or growth schedule; the produced bytes and the success/failure return are unchanged at every size that fits, so no harness-scale input can separate it. G differs: the return path changes (outofmem vs success), but only at multi-GB sizes. Recheck of all 23 C rows: jpeg 445:48 +/ and 445:64 -/* (4); jpeg 455:52/68/72 (6); jpeg 1437:28/36/44 (6); ctx 264 (1); png 658 (3); png 660 >= (1); zlib 348 (2). All 23 meet the criterion.
- Proposed kill tests: evidence/stb_image/proposals/A8B_VECTORS.md. Nothing applied.
- Limits: this is code reading, not execution. The lock stayed on; no kill vector was run. The 26 timeouts are hangs caught by the 730 s budget, not by a test.

Disclosure: 30 JPEG-run cases were counted as cb_prefix_took_untranslated_loader, not as equivalence calls or divergences. Separately, the A6 history has 30 equivalence calls, 10 of which were disproven.

Disproven-call re-check: all ten prior equivalent calls that were disproven by later tests are caught in 6b: jpeg.rs 95:9, 98:21 (>, <= and < ==), 101:34, 109:53, 112:25, 292:27, 620:27 (<=) and 662:31. None is in missed.txt.

## Score

All numbers are printed by tools/a8b_score.py from the raw verdict files plus a8b_triage.json.

| treatment | numerator / denominator | score |
|---|---|---|
| hangs caught | 2,383 / 2,524 | 94.41 % |
| hangs excluded | 2,357 / 2,498 | 94.36 % |
| hangs missed | 2,357 / 2,524 | 93.38 % |
| equivalents out (E only), hangs caught | 2,383 / 2,518 | 94.64 % |
| equivalents out (E only), hangs excluded | 2,357 / 2,492 | 94.58 % |
| equivalents out (E only), hangs missed | 2,357 / 2,518 | 93.61 % |

The equivalents-out line subtracts the 6 E calls only; it never subtracts U. C is not subtracted: those 23 mutants do change behavior, but no harness-scale input separates them. The line is conditional, not a headline. The only measured wrong-call rate is A6f: 10 of 30 equivalence calls were disproven = 33.33 %. The 6 A8b E calls have not been tested under the lock, so that error bar applies. Lead with the raw three treatments. A separate E+C scale-adjusted line would be 95.51 / 95.46 / 94.47, but C mutants change behavior and that line is not an equivalence adjustment.

## Score inputs

- Raw counts: caught 2357, missed 141, timeout 26, unviable 201, total 2725, testable 2524.
- Triage counts: real gap 117, equivalent 6, untestable at scale 23, unconfirmed 21.
- Classes: K 110, G 7, E 6, C 23, U 21.
- Carry-over split: U 20, K 10, G 2, C 8, E 1.
- New split: K 100, G 5, E 5, C 15, U 1.
- Wrong-call rate: 10 / 30 = 33.33 % (A6f); 0 of the 6 A8b E claims tested.

## Triage table

Class key: K = real gap; G = real gap needing a huge/hostile input; E = equivalent; C = untestable at harness scale (not equivalence); U = unconfirmed. Carry = exact row present in the A6f missed list, with the earlier call reused. Test IDs refer to evidence/stb_image/proposals/A8B_VECTORS.md.

| mutant | class | carry | why / proposed test |
|---|---|---|---|
| convert.rs:46:10 replace < with <= in addints_valid | K | no | addints_valid overflow guard; signs differ at i32 bounds. Test: A8B-C1 |
| convert.rs:46:14 replace && with || in addints_valid | K | no | addints_valid overflow guard; signs differ at i32 bounds. Test: A8B-C1 |
| convert.rs:46:19 replace < with <= in addints_valid | K | no | addints_valid overflow guard; signs differ at i32 bounds. Test: A8B-C1 |
| convert.rs:62:10 replace < with <= in mul2shorts_valid | K | no | mul2shorts_valid: b==0 takes the negative branch and divides by zero. Test: A8B-C1 |
| convert.rs:78:5 replace malloc_sized -> Option<Vec<T>> with Some(vec![]) | K | no | malloc_sized: negative bytes must return None; mutant returns/accepts. Test: A8B-C2 |
| convert.rs:78:14 replace < with <= in malloc_sized | K | no | malloc_sized: negative bytes must return None; mutant returns/accepts. Test: A8B-C2 |
| convert.rs:78:14 replace < with == in malloc_sized | K | no | malloc_sized: negative bytes must return None; mutant returns/accepts. Test: A8B-C2 |
| convert.rs:82:35 replace / with % in malloc_sized | K | no | malloc_sized: element count must be bytes/size_of; mutant changes length. Test: A8B-C2 |
| convert.rs:82:35 replace / with * in malloc_sized | K | no | malloc_sized: element count must be bytes/size_of; mutant changes length. Test: A8B-C2 |
| convert.rs:129:37 replace || with && in convert_format | K | no | convert_format: one invalid req_comp/img_n must fail. Test: A8B-C3 |
| convert.rs:140:29 replace == with != in convert_format | K | no | convert_format: esz==1 selects the 8-bit byte count. Test: A8B-C3 |
| convert.rs:240:14 replace + with - in vertical_flip | K | no | vertical_flip bounds check; small/odd height. Test: A8B-C4 |
| convert.rs:253:56 replace * with + in ldr_to_hdr | K | no | ldr_to_hdr allocation x*y*comp; small dims with comp>1. Test: A8B-C5 |
| convert.rs:253:56 replace * with / in ldr_to_hdr | K | no | ldr_to_hdr allocation x*y*comp; small dims with comp>1. Test: A8B-C5 |
| convert.rs:253:71 replace * with + in ldr_to_hdr | K | no | ldr_to_hdr allocation x*y*comp; small dims with comp>1. Test: A8B-C5 |
| convert.rs:253:71 replace * with / in ldr_to_hdr | K | no | ldr_to_hdr allocation x*y*comp; small dims with comp>1. Test: A8B-C5 |
| convert.rs:279:55 replace * with + in hdr_to_ldr | K | no | hdr_to_ldr allocation x*y*comp; small dims with comp>1. Test: A8B-C5 |
| convert.rs:279:55 replace * with / in hdr_to_ldr | K | no | hdr_to_ldr allocation x*y*comp; small dims with comp>1. Test: A8B-C5 |
| convert.rs:279:70 replace * with + in hdr_to_ldr | K | no | hdr_to_ldr allocation x*y*comp; small dims with comp>1. Test: A8B-C5 |
| convert.rs:279:70 replace * with / in hdr_to_ldr | K | no | hdr_to_ldr allocation x*y*comp; small dims with comp>1. Test: A8B-C5 |
| convert.rs:286:22 replace < with <= in hdr_to_ldr | K | no | hdr_to_ldr clamp z<0; negative pixel after gamma. Test: A8B-C5 |
| convert.rs:287:22 replace > with >= in hdr_to_ldr | K | no | hdr_to_ldr clamp z>255; pixel above 255 after gamma. Test: A8B-C5 |
| ctx.rs:224:9 replace Ctx<'a>::at_eof -> bool with false | K | no | at_eof always false; parser never sees EOF -> hang. Test: A8B-T2 |
| ctx.rs:225:16 delete ! in Ctx<'a>::at_eof | K | no | at_eof ! deleted; inverted EOF -> hang. Test: A8B-T2 |
| ctx.rs:241:14 replace < with <= in Ctx<'a>::skip | K | no | skip: negative n must not be cast to usize. Test: A8B-T1 |
| ctx.rs:248:21 replace < with <= in Ctx<'a>::skip | K | no | skip: blen<n must consume the source remainder. Test: A8B-T1 |
| ctx.rs:264:38 replace - with + in Ctx<'a>::getn_extend | C | no | getn_extend: reserve(n+blen) only over-reserves; output unchanged. Test: - |
| info.rs:30:29 replace << with >> in bmp_set_mask_defaults | U | no | A6f unconfirmed E: BMP default mask shift; no input distinguished it in A6f. Test: - |
| info.rs:31:29 replace << with >> in bmp_set_mask_defaults | U | no | A6f unconfirmed E: BMP default mask shift. Test: - |
| info.rs:34:31 replace << with >> in bmp_set_mask_defaults | U | no | A6f unconfirmed E: BMP default mask shift. Test: - |
| info.rs:35:31 replace << with >> in bmp_set_mask_defaults | U | no | A6f unconfirmed E: BMP default mask shift. Test: - |
| info.rs:114:37 replace += with *= in bmp_parse_header | U | no | A6f unconfirmed E: extra_read accounting. Test: - |
| info.rs:114:37 replace += with -= in bmp_parse_header | U | no | A6f unconfirmed E: extra_read accounting. Test: - |
| info.rs:154:9 delete field all_a from struct BmpData expression in bmp_info | U | no | A6f unconfirmed E: all_a default deleted. Test: - |
| info.rs:392:17 replace > with == in gif_header_info | U | no | A6f unconfirmed E: GIF dimension bound ==/>= variant. Test: - |
| info.rs:392:17 replace > with >= in gif_header_info | U | no | A6f unconfirmed E: GIF dimension bound ==/>= variant. Test: - |
| info.rs:395:17 replace > with == in gif_header_info | U | no | A6f unconfirmed E: GIF dimension bound ==/>= variant. Test: - |
| info.rs:395:17 replace > with >= in gif_header_info | U | no | A6f unconfirmed E: GIF dimension bound ==/>= variant. Test: - |
| info.rs:423:5 replace hdr_gettoken -> Vec<u8> with vec![0] | K | no | hdr_gettoken returns vec![0]/vec![1]; HDR parser never terminates. Test: A8B-T3 |
| info.rs:423:5 replace hdr_gettoken -> Vec<u8> with vec![1] | K | no | hdr_gettoken returns vec![0]/vec![1]; HDR parser never terminates. Test: A8B-T3 |
| info.rs:427:39 replace - with + in hdr_gettoken | K | no | A6f K, reproduced: HDR token flush at 1023 bytes. Test: H08 (A6F) |
| info.rs:427:39 replace - with / in hdr_gettoken | K | no | A6f K, reproduced: HDR token flush at 1023 bytes. Test: H08 (A6F) |
| info.rs:429:33 replace && with || in hdr_gettoken | K | no | hdr_gettoken flush loop ||; calls get8 at EOF -> hang. Test: A8B-T3 |
| info.rs:445:11 replace += with *= in strtol10 | K | no | strtol10 whitespace i*=1; infinite loop. Test: A8B-T4 |
| info.rs:455:67 replace + with * in strtol10 | K | no | A6f K, reproduced: HDR strtol saturation cap. Test: H07 (A6F) |
| info.rs:455:67 replace + with - in strtol10 | K | no | strtol10 saturating cap one below i64::MAX; same HDR vector. Test: H07 (A6F) |
| info.rs:456:11 replace += with *= in strtol10 | K | no | strtol10 digit i*=1; infinite loop. Test: A8B-T4 |
| info.rs:523:15 delete ! in pnm_skip_whitespace | K | no | pnm_skip_whitespace conditions; infinite comment loop. Test: A8B-T4 |
| info.rs:523:29 replace && with || in pnm_skip_whitespace | K | no | pnm_skip_whitespace conditions; infinite comment loop. Test: A8B-T4 |
| info.rs:523:35 replace != with == in pnm_skip_whitespace | K | no | pnm_skip_whitespace conditions; infinite comment loop. Test: A8B-T4 |
| info.rs:523:44 replace && with || in pnm_skip_whitespace | K | no | pnm_skip_whitespace conditions; infinite comment loop. Test: A8B-T4 |
| info.rs:523:50 replace != with == in pnm_skip_whitespace | K | no | pnm_skip_whitespace conditions; infinite comment loop. Test: A8B-T4 |
| info.rs:536:18 replace > with == in pnm_getinteger | K | no | A6f K, reproduced: PNM 32-bit parse boundary. Test: N01-N04 (A6F) |
| info.rs:536:18 replace > with >= in pnm_getinteger | K | no | A6f K, reproduced: PNM 32-bit parse boundary. Test: N01-N04 (A6F) |
| info.rs:536:30 replace || with && in pnm_getinteger | K | no | A6f K, reproduced: PNM 32-bit parse boundary. Test: N01-N04 (A6F) |
| info.rs:536:67 replace > with < in pnm_getinteger | K | no | A6f K, reproduced: PNM 32-bit parse boundary. Test: N01-N04 (A6F) |
| info.rs:536:67 replace > with == in pnm_getinteger | K | no | A6f K, reproduced: PNM 32-bit parse boundary. Test: N01-N04 (A6F) |
| info.rs:536:67 replace > with >= in pnm_getinteger | K | no | A6f K, reproduced: PNM 32-bit parse boundary. Test: N01-N04 (A6F) |
| jpeg.rs:272:31 replace || with && in Jpeg::process_marker | K | no | DHT selector: tc>1 or th>3 must be rejected; mutant accepts one bad half. Test: A8B-J1 |
| jpeg.rs:368:22 replace > with == in Jpeg::process_frame_header | U | no | A6f unconfirmed E: JPEG dimension bound ==/>= variant. Test: - |
| jpeg.rs:368:22 replace > with >= in Jpeg::process_frame_header | U | no | A6f unconfirmed E: JPEG dimension bound ==/>= variant. Test: - |
| jpeg.rs:371:22 replace > with == in Jpeg::process_frame_header | U | no | A6f unconfirmed E: JPEG dimension bound ==/>= variant. Test: - |
| jpeg.rs:371:22 replace > with >= in Jpeg::process_frame_header | U | no | A6f unconfirmed E: JPEG dimension bound ==/>= variant. Test: - |
| jpeg.rs:445:17 replace || with && in Jpeg::process_frame_header | G | no | A6f G: graceful outofmem vs real allocation; needs >2 GB. Test: A8B-G1 |
| jpeg.rs:445:48 replace * with + in Jpeg::process_frame_header | C | no | A6f C: only the throwaway allocation probe changes. Test: - |
| jpeg.rs:445:48 replace * with / in Jpeg::process_frame_header | C | no | A6f C: only the throwaway allocation probe changes. Test: - |
| jpeg.rs:445:64 replace + with * in Jpeg::process_frame_header | C | no | A6f C: only the throwaway allocation probe changes. Test: - |
| jpeg.rs:445:64 replace + with - in Jpeg::process_frame_header | C | no | A6f C: only the throwaway allocation probe changes. Test: - |
| jpeg.rs:455:21 replace || with && in Jpeg::process_frame_header | G | no | graceful outofmem vs real allocation; needs >2 GB. Test: A8B-G1 |
| jpeg.rs:455:52 replace * with + in Jpeg::process_frame_header | C | no | JPEG coefficient allocation probe; capacity-only. Test: - |
| jpeg.rs:455:52 replace * with / in Jpeg::process_frame_header | C | no | JPEG coefficient allocation probe; capacity-only. Test: - |
| jpeg.rs:455:68 replace * with + in Jpeg::process_frame_header | C | no | JPEG coefficient allocation probe; capacity-only. Test: - |
| jpeg.rs:455:68 replace * with / in Jpeg::process_frame_header | C | no | JPEG coefficient allocation probe; capacity-only. Test: - |
| jpeg.rs:455:72 replace + with * in Jpeg::process_frame_header | C | no | JPEG coefficient allocation probe; capacity-only. Test: - |
| jpeg.rs:455:72 replace + with - in Jpeg::process_frame_header | C | no | JPEG coefficient allocation probe; capacity-only. Test: - |
| jpeg.rs:468:38 delete - in Jpeg::decode_header | K | no | app14_color_transform default -1; JPEG without APP14. Test: A8B-J2 |
| jpeg.rs:554:24 delete - in Jpeg::huff_decode | K | no | huff_decode sz>code_bits error return; malformed code. Test: A8B-J3 |
| jpeg.rs:562:31 replace + with * in Jpeg::huff_decode | K | no | huff_decode FAST_BITS+1 start; slow-path 16-bit code. Test: A8B-J3 |
| jpeg.rs:562:31 replace + with - in Jpeg::huff_decode | K | no | huff_decode FAST_BITS+1 start; slow-path 16-bit code. Test: A8B-J3 |
| jpeg.rs:568:28 replace -= with += in Jpeg::huff_decode | K | no | huff_decode k==17 error path; malformed code. Test: A8B-J3 |
| jpeg.rs:568:28 replace -= with /= in Jpeg::huff_decode | K | no | huff_decode k==17 error path; malformed code. Test: A8B-J3 |
| jpeg.rs:571:21 replace > with == in Jpeg::huff_decode | K | no | huff_decode k>code_bits guard; code longer than available bits. Test: A8B-J3 |
| jpeg.rs:571:21 replace > with >= in Jpeg::huff_decode | K | no | A6f K, reproduced: 16-bit Huffman code. Test: J02 (A6F) |
| jpeg.rs:572:20 delete - in Jpeg::huff_decode | E | no | A6f E: k > code_bits guard unreachable; every call site refills. Test: - |
| jpeg.rs:578:20 delete - in Jpeg::huff_decode | K | no | huff_decode symbol-id bounds error return; malformed code. Test: A8B-J3 |
| jpeg.rs:589:27 replace < with <= in Jpeg::extend_receive | U | no | A6f unconfirmed E: extend_receive refill boundary. Test: - |
| jpeg.rs:605:27 replace < with <= in Jpeg::get_bits | U | no | A6f unconfirmed E: get_bits refill boundary. Test: - |
| jpeg.rs:605:27 replace < with == in Jpeg::get_bits | K | no | get_bits refill only on equality; straddling bit read. Test: A8B-J4 |
| jpeg.rs:636:27 replace < with <= in Jpeg::decode_block | K | no | decode_block refill at exactly 16 bits; straddling code. Test: A8B-J4 |
| jpeg.rs:636:27 replace < with == in Jpeg::decode_block | U | no | A6f unconfirmed E: decode_block refill boundary (same line). Test: - |
| jpeg.rs:714:27 replace < with <= in Jpeg::decode_block_prog_dc | U | no | A6f unconfirmed E: progressive DC refill boundary. Test: - |
| jpeg.rs:714:27 replace < with == in Jpeg::decode_block_prog_dc | K | no | progressive DC refill only on equality; straddling bit read. Test: A8B-J4 |
| jpeg.rs:751:19 replace > with >= in Jpeg::refine | K | no | refine: positive coefficient test; progressive refinement. Test: A8B-J5 |
| jpeg.rs:773:35 replace < with <= in Jpeg::decode_block_prog_ac | U | no | A6f unconfirmed E: progressive AC refill boundary. Test: - |
| jpeg.rs:776:65 replace & with | in Jpeg::decode_block_prog_ac | K | no | progressive AC fast index mask; mutant ORs the mask. Test: A8B-J5 |
| jpeg.rs:907:31 replace < with <= in Jpeg::restart_stop | U | no | A6f unconfirmed E: restart_stop refill boundary. Test: - |
| jpeg.rs:1419:32 replace + with * in jpeg_load | K | no | jpeg_load line buffer img_x+3; narrow image. Test: A8B-J6 |
| jpeg.rs:1437:9 replace || with && in jpeg_load | G | no | A6f G: 8-bit output allocation guard; needs >2 GB. Test: A8B-G1 |
| jpeg.rs:1437:28 replace * with + in jpeg_load | C | no | A6f C: only the throwaway allocation probe changes. Test: - |
| jpeg.rs:1437:28 replace * with / in jpeg_load | C | no | A6f C: only the throwaway allocation probe changes. Test: - |
| jpeg.rs:1437:36 replace * with + in jpeg_load | C | no | A6f C: only the throwaway allocation probe changes. Test: - |
| jpeg.rs:1437:36 replace * with / in jpeg_load | C | no | A6f C: only the throwaway allocation probe changes. Test: - |
| jpeg.rs:1437:44 replace + with * in jpeg_load | C | no | A6f C: only the throwaway allocation probe changes. Test: - |
| jpeg.rs:1437:44 replace + with - in jpeg_load | C | no | A6f C: only the throwaway allocation probe changes. Test: - |
| jpeg.rs:1460:17 delete match arm (1, 1) in jpeg_load | K | no | jpeg_load 1x1 sampling arm; no-resample path. Test: A8B-J7 |
| lib.rs:194:5 replace _keep with () | E | no | _keep only suppresses unused warnings; no runtime output. Test: - |
| png.rs:30:19 replace < with <= in paeth | E | no | paeth lo: a==b makes both branches equal. Test: - |
| png.rs:31:19 replace < with <= in paeth | E | no | paeth hi: a==b makes both branches equal. Test: - |
| png.rs:90:36 replace * with + in create_png_image_raw | K | no | PNG out_samples x*y*out_n; small dimensions. Test: A8B-P1 |
| png.rs:90:36 replace * with / in create_png_image_raw | K | no | PNG out_samples x*y*out_n; small dimensions. Test: A8B-P1 |
| png.rs:90:51 replace * with + in create_png_image_raw | K | no | PNG out_samples x*y*out_n; small dimensions. Test: A8B-P1 |
| png.rs:90:51 replace * with / in create_png_image_raw | K | no | PNG out_samples x*y*out_n; small dimensions. Test: A8B-P1 |
| png.rs:94:18 replace == with != in create_png_image_raw | K | no | PNG depth==16 selects the sample buffer. Test: A8B-P1 |
| png.rs:100:22 replace || with && in create_png_image_raw | K | no | PNG outofmem check; zero-size and huge dimensions. Test: A8B-P2 |
| png.rs:100:38 replace > with < in create_png_image_raw | K | no | PNG outofmem check; zero-size and huge dimensions. Test: A8B-P2 |
| png.rs:100:38 replace > with == in create_png_image_raw | K | no | PNG outofmem check; zero-size and huge dimensions. Test: A8B-P2 |
| png.rs:100:38 replace > with >= in create_png_image_raw | K | no | PNG outofmem check; zero-size and huge dimensions. Test: A8B-P2 |
| png.rs:122:62 replace * with + in create_png_image_raw | K | no | PNG filter buffer iwb*2; width >2. Test: A8B-P1 |
| png.rs:122:62 replace * with / in create_png_image_raw | K | no | PNG filter buffer iwb*2; width >2. Test: A8B-P1 |
| png.rs:139:61 replace == with != in create_png_image_raw | K | no | PNG filter row parity; filtered rows. Test: A8B-P3 |
| png.rs:227:55 replace | with ^ in create_png_image_raw | K | no | PNG 16-bit big-endian combine; | vs &. Test: A8B-P1 |
| png.rs:266:27 replace * with / in create_png_image | K | no | PNG out_bytes out_n*bytes. Test: A8B-P1 |
| png.rs:284:28 replace * with + in create_png_image | K | no | PNG final allocation total*bytes. Test: A8B-P1 |
| png.rs:284:28 replace * with / in create_png_image | K | no | PNG final allocation total*bytes. Test: A8B-P1 |
| png.rs:337:18 replace == with != in create_png_image | K | no | PNG interlaced final buffer depth==16. Test: A8B-P4 |
| png.rs:394:58 replace * with + in expand_png_palette | K | no | PNG palette expansion pixel_count*pal_img_n. Test: A8B-P5 |
| png.rs:394:58 replace * with / in expand_png_palette | K | no | PNG palette expansion pixel_count*pal_img_n. Test: A8B-P5 |
| png.rs:469:5 replace png_type -> u32 with 0 | K | no | png_type -> 0; every chunk type collapses. Test: A8B-T5 |
| png.rs:503:18 replace match guard t == png_type(b'C', b'g', b'B', b'I') with true in parse_png_file | K | no | CgBI guard true/!=; wrong chunk branch. Test: A8B-T5 |
| png.rs:503:20 replace == with != in parse_png_file | K | no | CgBI guard true/!=; wrong chunk branch. Test: A8B-T5 |
| png.rs:569:18 replace match guard t == png_type(b'P', b'L', b'T', b'E') with true in parse_png_file | K | no | PLTE guard true/!=; wrong chunk branch. Test: A8B-T5 |
| png.rs:569:20 replace == with != in parse_png_file | K | no | PLTE guard true/!=; wrong chunk branch. Test: A8B-T5 |
| png.rs:636:18 replace match guard t == png_type(b'I', b'D', b'A', b'T') with true in parse_png_file | K | no | IDAT guard true; wrong chunk branch. Test: A8B-T5 |
| png.rs:656:36 replace > with >= in parse_png_file | K | no | PNG idata_limit growth: > vs ==. Test: A8B-P6 |
| png.rs:657:36 replace == with != in parse_png_file | K | no | idata_limit==0 -> !=; growth loop. Test: A8B-T5 |
| png.rs:658:51 replace > with < in parse_png_file | C | no | PNG initial idata_limit choice; the while loop still grows to fit. Test: - |
| png.rs:658:51 replace > with == in parse_png_file | C | no | PNG initial idata_limit choice; the while loop still grows to fit. Test: - |
| png.rs:658:51 replace > with >= in parse_png_file | C | no | PNG initial idata_limit choice; the while loop still grows to fit. Test: - |
| png.rs:660:43 replace > with == in parse_png_file | K | no | PNG idata_limit growth loop: > vs ==. Test: A8B-P6 |
| png.rs:660:43 replace > with >= in parse_png_file | C | no | PNG growth on equality only grows earlier; output unchanged. Test: - |
| png.rs:745:27 replace & with ^ in parse_png_file | K | no | chunk-type bit test & -> |/^; wrong branch. Test: A8B-T5 |
| png.rs:745:27 replace & with | in parse_png_file | K | no | chunk-type bit test & -> |/^; wrong branch. Test: A8B-T5 |
| zlib.rs:63:25 replace != with == in ZHuffman::build | K | no | ZHuffman over-subscribed code check; sizes!=0 guard. Test: A8B-Z1 |
| zlib.rs:75:39 replace | with ^ in ZHuffman::build | E | no | fastv (s<<9)|i: bit ranges disjoint, so | == ^. Test: - |
| zlib.rs:82:27 replace += with *= in ZHuffman::build | K | no | ZHuffman fast fill j*=1<<s or << -> >>; hang. Test: A8B-T6 |
| zlib.rs:82:32 replace << with >> in ZHuffman::build | K | no | ZHuffman fast fill j*=1<<s or << -> >>; hang. Test: A8B-T6 |
| zlib.rs:175:32 replace + with * in Bits<'_>::decode_slowpath | K | no | decode_slowpath start ZFAST_BITS+1. Test: A8B-Z2 |
| zlib.rs:175:32 replace + with - in Bits<'_>::decode_slowpath | K | no | decode_slowpath start ZFAST_BITS+1. Test: A8B-Z2 |
| zlib.rs:177:15 replace += with *= in Bits<'_>::decode_slowpath | K | no | decode_slowpath s*=1; hang. Test: A8B-T6 |
| zlib.rs:184:20 delete - in Bits<'_>::decode_slowpath | K | no | decode_slowpath out-of-range symbol error return. Test: A8B-Z2 |
| zlib.rs:188:20 delete - in Bits<'_>::decode_slowpath | K | no | decode_slowpath size mismatch error return. Test: A8B-Z2 |
| zlib.rs:261:27 replace < with <= in Zbuf<'a>::zexpand | G | no | zexpand 4 GB overflow guard; needs ~4 GB output. Test: A8B-G2 |
| zlib.rs:261:27 replace < with == in Zbuf<'a>::zexpand | G | no | zexpand 4 GB overflow guard; needs ~4 GB output. Test: A8B-G2 |
| zlib.rs:264:18 replace == with != in Zbuf<'a>::zexpand | K | no | zexpand limit==0 deliberate fix; mutant loops forever. Test: A8B-Z3 |
| zlib.rs:268:37 replace > with >= in Zbuf<'a>::zexpand | K | no | zexpand growth loop > vs ==. Test: A8B-Z3 |
| zlib.rs:269:22 replace > with == in Zbuf<'a>::zexpand | G | no | zexpand limit overflow guard; near 2 GB. Test: A8B-G2 |
| zlib.rs:269:22 replace > with >= in Zbuf<'a>::zexpand | G | no | zexpand limit overflow guard; near 2 GB. Test: A8B-G2 |
| zlib.rs:272:19 replace *= with += in Zbuf<'a>::zexpand | K | no | zexpand limit/=2; hang. Test: A8B-T6 |
| zlib.rs:272:19 replace *= with /= in Zbuf<'a>::zexpand | K | no | zexpand limit/=2; hang. Test: A8B-T6 |
| zlib.rs:348:38 replace + with * in Zbuf<'a>::compute_huffman_codes | C | no | lencodes array larger than needed; capacity only. Test: - |
| zlib.rs:348:38 replace + with - in Zbuf<'a>::compute_huffman_codes | K | no | lencodes array 286+32-137 too small; many code lengths. Test: A8B-Z4 |
| zlib.rs:348:43 replace + with * in Zbuf<'a>::compute_huffman_codes | C | no | lencodes array larger than needed; capacity only. Test: - |
| zlib.rs:381:25 replace - with + in Zbuf<'a>::compute_huffman_codes | K | no | compute_huffman_codes ntot-n check; too many lengths. Test: A8B-Z4 |
| zlib.rs:400:23 replace & with | in Zbuf<'a>::parse_uncompressed_block | E | no | b.num_bits|7 is nonzero when &7 is 0; zreceive(0) is a no-op. Test: - |
| zlib.rs:406:18 replace < with <= in Zbuf<'a>::parse_uncompressed_block | K | no | parse_uncompressed_block header write k<len. Test: A8B-Z5 |
| zlib.rs:413:23 replace < with > in Zbuf<'a>::parse_uncompressed_block | K | no | parse_uncompressed_block negative bits check. Test: A8B-Z5 |
| zlib.rs:419:15 replace += with *= in Zbuf<'a>::parse_uncompressed_block | K | no | parse_uncompressed_block k*=1; hang. Test: A8B-T6 |

## Provenance

- Raw run: evidence/stb_image/mutants_run_a8b/mutants.out (2,725 mutants; 26 log files per mutant class; 2,726 log files including the baseline).
- Triage counts: evidence/stb_image/a8b_triage.json, generated from the raw lists by the classification pass.
- Score: tools/a8b_score.py.
- Gate: tools/a8.sh run6; the fix is in this revision. The invalid run is still under mutants_run_a8 and is not read here.
- Previous triage: evidence/stb_image/TRIAGE_A6F.md and MUTATION_A6f.md. The 10 disproven equivalence calls are listed there; all are in caught.txt in this run.

The measurement lock stayed on. No file under targets/stb_image/core, targets/stb_image/harness, targets/stb_image/oracle, verimun-diff or Cargo.toml was changed by this write-up.

```json
{
 "registered_total": 2725,
 "caught": 2357,
 "missed": 141,
 "hangs": 26,
 "unviable": 201,
 "testable": 2524,
 "scores": {
  "hangs_caught": 94.41,
  "hangs_excluded": 94.36,
  "hangs_missed": 93.38
 },
 "equivalents_out": {
  "hangs_caught": 94.64,
  "hangs_excluded": 94.58,
  "hangs_missed": 93.61
 },
 "triage": {
  "real_gap": 117,
  "equivalent": 6,
  "untestable_at_scale": 23,
  "unconfirmed": 21
 },
 "wrong_call_rate": 33.33,
 "readme_sentence": "A8b: 2,725 registered; 2,357 caught, 141 missed, 26 hangs, 201 unviable; raw 94.41 / 94.36 / 93.38; equivalents-out (E only) 94.64 / 94.58 / 93.61; 117 real gap, 6 equivalent, 23 untestable at scale, 21 unconfirmed; 10/30 prior wrong-call rate on E claims. Details: evidence/stb_image/MUTATION_A8B.md."
}
```
