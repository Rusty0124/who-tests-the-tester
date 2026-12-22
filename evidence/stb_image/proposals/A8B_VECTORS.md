# A8b proposed kill vectors (2026-10-20)

Status: proposals only. The measurement lock is on; none of these tests has been added to the harness, and no mutant was re-run. Each vector names the class it is meant to kill and the A8b table rows it covers.

## convert.rs

- A8B-C1 (K, convert.rs 46 and 62). Drive addints_valid and mul2shorts_valid at the i32 boundaries: both operands negative and both positive at INT_MIN/INT_MAX, and b == 0 for mul2shorts_valid. Expected: the C returns the overflow/underflow answer; the mutants return the opposite branch or divide by zero.
- A8B-C2 (K, convert.rs 78 and 82). Call malloc_sized with negative bytes and with an odd byte count for a u16 element. Expected: negative returns None; odd bytes must truncate to bytes / size_of, not modulo or the raw byte count.
- A8B-C3 (K, convert.rs 129 and 140). convert_format with one invalid component count (req_comp=5, img_n=3) and with 16-bit samples. Expected: the invalid count fails; the 16-bit byte count is req_comp * x * y * 2.
- A8B-C4 (K, convert.rs 240). vertical_flip on a 1-pixel-high and a 3-pixel-high image with a row length larger than the image remainder. Expected: the bounds check must not subtract the row length.
- A8B-C5 (K, convert.rs 253, 279, 286, 287). ldr_to_hdr and hdr_to_ldr with x=2, y=2, comp=4, and with pixels that produce a negative value and a value above 255 after gamma. Expected: allocation x*y*comp and clamps at 0 and 255.

## ctx.rs and info.rs

- A8B-T1 (K, ctx.rs 241 and 248). skip with a negative n, and skip across the buffer boundary where blen < n. Expected: negative n is rejected or saturates; the source is skipped by the remainder.
- A8B-T2 (K/hang, ctx.rs 224 and 225). at_eof false and the deleted ! variant: parse a truncated HDR/PNM stream. Expected: termination, not a loop; the current detection is only the 730 s budget.
- A8B-T3 (K/hang, info.rs 423 and 429). hdr_gettoken returning vec![0]/vec![1] and the || flush loop: a 1023-byte -Y line and a line that ends at EOF. Expected: the token and the flush terminate.
- A8B-T4 (K/hang, info.rs 445, 456, 523). strtol10 whitespace/digit loops and pnm_skip_whitespace comment loops: a header with leading whitespace and a comment that reaches EOF. Expected: termination with the C's token position.

## jpeg.rs

- A8B-J1 (K, jpeg.rs 272). A DHT with tc=2 or th=4 (one bad half). Expected: bad DHT header; the mutant accepts one half.
- A8B-J2 (K, jpeg.rs 468). A JPEG without APP14 and with a non-default component transform. Expected: the default -1, not 1, when APP14 is absent.
- A8B-J3 (K, jpeg.rs 554, 562, 568, 571, 578). A Huffman table with a 16-bit code and a truncated entropy stream; exercise the k == 17 error path and the out-of-range symbol path. Expected: -1; the mutants return 1 or shift the bit buffer.
- A8B-J4 (K, jpeg.rs 605, 636, 714). A bit read that straddles the 16-bit refill boundary (exactly 16 bits available). Expected: refill when code_bits < n, not only when equal.
- A8B-J5 (K, jpeg.rs 751 and 776). A progressive JPEG with a nonzero coefficient whose refinement bit is set, and a progressive AC scan. Expected: the sign-aware refinement and the fast-AC mask.
- A8B-J6 (K, jpeg.rs 1419). A narrow JPEG (img_x < 3) that exercises the upsample line buffer. Expected: img_x + 3 bytes.
- A8B-J7 (K, jpeg.rs 1460). A JPEG with 1x1 sampling (no chroma subsampling). Expected: the (1,1) copy arm.

## png.rs

- A8B-P1 (K, png.rs 90, 94, 122, 227, 266, 284). Small PNGs with depth 8 and 16, out_n from 1 to 4, a 16-bit big-endian pixel, and a width greater than 2. Expected: x*y*out_n samples, the depth-selected buffer, the iwb*2 filter buffer, and the big-endian |.
- A8B-P2 (K, png.rs 100). A zero-size PNG and a huge-dimension PNG that fails mad3sizes_valid. Expected: the outofmem branch.
- A8B-P3 (K, png.rs 139). A filtered PNG with an odd and an even row. Expected: cur/prior swap on j & 1 == 0.
- A8B-P4 (K, png.rs 337). An interlaced 16-bit PNG whose pass 0 is non-empty. Expected: the depth == 16 final buffer.
- A8B-P5 (K, png.rs 394). A palette PNG with pixel_count * pal_img_n. Expected: the expanded length.
- A8B-P6 (K, png.rs 656 and 660). A PNG chunk whose length is larger than the initial idata_limit. Expected: grow the buffer; do not wait for equality.

## zlib.rs

- A8B-Z1 (K, zlib.rs 63). An over-subscribed Huffman table (sizes[i] != 0 and code > 1<<i). Expected: bad codelengths.
- A8B-Z2 (K, zlib.rs 175, 184, 188). A deflate stream that needs decode_slowpath, including an out-of-range symbol and a size mismatch. Expected: the slow path start and -1 returns.
- A8B-Z3 (K, zlib.rs 264 and 268). A zexpand case with limit == 0 and a block that lands exactly on the limit. Expected: the deliberate limit = 1 fix and the growth loop.
- A8B-Z4 (K, zlib.rs 348 and 381). A dynamic Huffman block with many code lengths. Expected: the 455-byte lencodes array and the ntot - n check.
- A8B-Z5 (K, zlib.rs 406 and 413). An uncompressed deflate block whose header spans more than four bytes. Expected: write each header byte and reject negative bits.
- A8B-G1 (G, jpeg.rs 445:17 and 1437:9). A frame or output size that makes the C malloc fail but the real Rust allocation succeed; >2 GB. Expected: the graceful outofmem. Deferred until a machine with enough memory and a clear allocation policy.
- A8B-G2 (G, zlib.rs 261 and 269). A zexpand near the 4 GB / 2 GB limits. Expected: the overflow guard. Deferred.

## C rows

C rows are not vectors. They are untestable at harness scale, not equivalent; their mutations change only a reservation/probe size or growth schedule. Only the K and G rows above are proposed kill tests. G vectors are deferred until a multi-GB allocation is available.

## Application rule

Apply these only after the freeze, with the lock off, one vector at a time. Prove each vector kills by applying the mutant token change to a scratch copy and quoting the raw failing line; keep a known-killable row as the positive control. A vector that cannot be shown to kill is not a kill vector.
