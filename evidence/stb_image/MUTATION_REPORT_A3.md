# MUTATION_REPORT_A3.md — PNG-slice mutation run under Amendment A3 (A3.1, A3.2)

Suite commit `a219e1f6ece097eaa6a8c4a8ab06e0332aaaf063` (tag `p3-t1-redteam`). 3 shards run back to back by `tools/a3_shards.sh 3 730 243`, `-j 4`, `--shard k/3` round-robin, minimum timeout 730 s. Baselines before shard 0 and after each shard: all passed (255 s, 249 s, 245 s, 245 s; limit 364 s). All 3 shards VALID (`evidence/stb_image/a3_shards_status.log`).

## Result: criterion met (>= 80 % on both treatments)

* Mutants run: 1212 (registered `--list` count 1212; shards [404, 404, 404]; 1212 unique; no difference, none missing).
* caught 1025, missed 73, timeout 15, unviable 99.
* Score, timeouts caught: **93.4 %**; timeouts excluded: **93.4 %**; timeouts missed (not gated): 92.1 %. Unviable excluded from every denominator.

## Per file (timeouts caught)

| file | caught | missed | timeout | unviable | score |
|---|---|---|---|---|---|
| convert.rs | 192 | 22 | 0 | 52 | 89.7 % |
| ctx.rs | 109 | 3 | 2 | 6 | 97.4 % |
| lib.rs | 38 | 1 | 0 | 5 | 97.4 % |
| png.rs | 404 | 27 | 8 | 31 | 93.8 % |
| zlib.rs | 282 | 20 | 5 | 5 | 93.5 % |

## Per shard

| shard | caught | missed | timeout | unviable |
|---|---|---|---|---|
| 0/3 | 342 | 28 | 3 | 31 |
| 1/3 | 333 | 29 | 7 | 35 |
| 2/3 | 350 | 16 | 5 | 33 |

## Timeouts (15)

* ctx.rs:225:16 — targets/stb_image/core/src/ctx.rs:225:16: delete ! in Ctx<'a>::at_eof (shard 0)
* png.rs:636:18 — targets/stb_image/core/src/png.rs:636:18: replace match guard t == png_type(b'I', b'D', b'A', b'T') with true in parse_png_file (shard 0)
* zlib.rs:82:32 — targets/stb_image/core/src/zlib.rs:82:32: replace << with >> in ZHuffman::build (shard 0)
* png.rs:503:18 — targets/stb_image/core/src/png.rs:503:18: replace match guard t == png_type(b'C', b'g', b'B', b'I') with true in parse_png_file (shard 1)
* png.rs:503:20 — targets/stb_image/core/src/png.rs:503:20: replace == with != in parse_png_file (shard 1)
* png.rs:569:20 — targets/stb_image/core/src/png.rs:569:20: replace == with != in parse_png_file (shard 1)
* png.rs:657:36 — targets/stb_image/core/src/png.rs:657:36: replace == with != in parse_png_file (shard 1)
* png.rs:745:27 — targets/stb_image/core/src/png.rs:745:27: replace & with | in parse_png_file (shard 1)
* zlib.rs:272:19 — targets/stb_image/core/src/zlib.rs:272:19: replace *= with /= in Zbuf<'a>::zexpand (shard 1)
* zlib.rs:419:15 — targets/stb_image/core/src/zlib.rs:419:15: replace += with *= in Zbuf<'a>::parse_uncompressed_block (shard 1)
* ctx.rs:224:9 — targets/stb_image/core/src/ctx.rs:224:9: replace Ctx<'a>::at_eof -> bool with false (shard 2)
* png.rs:569:18 — targets/stb_image/core/src/png.rs:569:18: replace match guard t == png_type(b'P', b'L', b'T', b'E') with true in parse_png_file (shard 2)
* png.rs:745:27 — targets/stb_image/core/src/png.rs:745:27: replace & with ^ in parse_png_file (shard 2)
* zlib.rs:82:27 — targets/stb_image/core/src/zlib.rs:82:27: replace += with *= in ZHuffman::build (shard 2)
* zlib.rs:177:15 — targets/stb_image/core/src/zlib.rs:177:15: replace += with *= in Bits<'_>::decode_slowpath (shard 2)

## Surviving mutants (73)

* convert.rs:82:35 — targets/stb_image/core/src/convert.rs:82:35: replace / with * in malloc_sized (shard 0)
* convert.rs:78:5 — targets/stb_image/core/src/convert.rs:78:5: replace malloc_sized -> Option<Vec<T>> with Some(vec![]) (shard 0)
* convert.rs:129:37 — targets/stb_image/core/src/convert.rs:129:37: replace || with && in convert_format (shard 0)
* convert.rs:240:14 — targets/stb_image/core/src/convert.rs:240:14: replace + with - in vertical_flip (shard 0)
* convert.rs:253:56 — targets/stb_image/core/src/convert.rs:253:56: replace * with / in ldr_to_hdr (shard 0)
* convert.rs:253:71 — targets/stb_image/core/src/convert.rs:253:71: replace * with + in ldr_to_hdr (shard 0)
* convert.rs:286:22 — targets/stb_image/core/src/convert.rs:286:22: replace < with <= in hdr_to_ldr (shard 0)
* convert.rs:279:55 — targets/stb_image/core/src/convert.rs:279:55: replace * with + in hdr_to_ldr (shard 0)
* convert.rs:287:22 — targets/stb_image/core/src/convert.rs:287:22: replace > with >= in hdr_to_ldr (shard 0)
* ctx.rs:248:21 — targets/stb_image/core/src/ctx.rs:248:21: replace < with <= in Ctx<'a>::skip (shard 0)
* ctx.rs:264:38 — targets/stb_image/core/src/ctx.rs:264:38: replace - with + in Ctx<'a>::getn_extend (shard 0)
* png.rs:30:19 — targets/stb_image/core/src/png.rs:30:19: replace < with <= in paeth (shard 0)
* png.rs:31:19 — targets/stb_image/core/src/png.rs:31:19: replace < with <= in paeth (shard 0)
* png.rs:90:36 — targets/stb_image/core/src/png.rs:90:36: replace * with + in create_png_image_raw (shard 0)
* png.rs:100:22 — targets/stb_image/core/src/png.rs:100:22: replace || with && in create_png_image_raw (shard 0)
* png.rs:100:38 — targets/stb_image/core/src/png.rs:100:38: replace > with >= in create_png_image_raw (shard 0)
* png.rs:122:62 — targets/stb_image/core/src/png.rs:122:62: replace * with / in create_png_image_raw (shard 0)
* png.rs:266:27 — targets/stb_image/core/src/png.rs:266:27: replace * with / in create_png_image (shard 0)
* png.rs:337:18 — targets/stb_image/core/src/png.rs:337:18: replace == with != in create_png_image (shard 0)
* png.rs:658:51 — targets/stb_image/core/src/png.rs:658:51: replace > with < in parse_png_file (shard 0)
* zlib.rs:75:39 — targets/stb_image/core/src/zlib.rs:75:39: replace | with ^ in ZHuffman::build (shard 0)
* zlib.rs:188:20 — targets/stb_image/core/src/zlib.rs:188:20: delete - in Bits<'_>::decode_slowpath (shard 0)
* zlib.rs:261:27 — targets/stb_image/core/src/zlib.rs:261:27: replace < with <= in Zbuf<'a>::zexpand (shard 0)
* zlib.rs:264:18 — targets/stb_image/core/src/zlib.rs:264:18: replace == with != in Zbuf<'a>::zexpand (shard 0)
* zlib.rs:268:37 — targets/stb_image/core/src/zlib.rs:268:37: replace > with >= in Zbuf<'a>::zexpand (shard 0)
* zlib.rs:269:22 — targets/stb_image/core/src/zlib.rs:269:22: replace > with >= in Zbuf<'a>::zexpand (shard 0)
* zlib.rs:272:19 — targets/stb_image/core/src/zlib.rs:272:19: replace *= with += in Zbuf<'a>::zexpand (shard 0)
* zlib.rs:348:43 — targets/stb_image/core/src/zlib.rs:348:43: replace + with * in Zbuf<'a>::compute_huffman_codes (shard 0)
* lib.rs:194:5 — targets/stb_image/core/src/lib.rs:194:5: replace _keep with () (shard 1)
* convert.rs:46:10 — targets/stb_image/core/src/convert.rs:46:10: replace < with <= in addints_valid (shard 1)
* convert.rs:46:14 — targets/stb_image/core/src/convert.rs:46:14: replace && with || in addints_valid (shard 1)
* convert.rs:46:19 — targets/stb_image/core/src/convert.rs:46:19: replace < with <= in addints_valid (shard 1)
* convert.rs:62:10 — targets/stb_image/core/src/convert.rs:62:10: replace < with <= in mul2shorts_valid (shard 1)
* convert.rs:78:14 — targets/stb_image/core/src/convert.rs:78:14: replace < with <= in malloc_sized (shard 1)
* convert.rs:140:29 — targets/stb_image/core/src/convert.rs:140:29: replace == with != in convert_format (shard 1)
* convert.rs:253:71 — targets/stb_image/core/src/convert.rs:253:71: replace * with / in ldr_to_hdr (shard 1)
* convert.rs:279:70 — targets/stb_image/core/src/convert.rs:279:70: replace * with + in hdr_to_ldr (shard 1)
* convert.rs:279:55 — targets/stb_image/core/src/convert.rs:279:55: replace * with / in hdr_to_ldr (shard 1)
* ctx.rs:241:14 — targets/stb_image/core/src/ctx.rs:241:14: replace < with <= in Ctx<'a>::skip (shard 1)
* png.rs:90:51 — targets/stb_image/core/src/png.rs:90:51: replace * with + in create_png_image_raw (shard 1)
* png.rs:90:36 — targets/stb_image/core/src/png.rs:90:36: replace * with / in create_png_image_raw (shard 1)
* png.rs:100:38 — targets/stb_image/core/src/png.rs:100:38: replace > with == in create_png_image_raw (shard 1)
* png.rs:284:28 — targets/stb_image/core/src/png.rs:284:28: replace * with + in create_png_image (shard 1)
* png.rs:394:58 — targets/stb_image/core/src/png.rs:394:58: replace * with + in expand_png_palette (shard 1)
* png.rs:656:36 — targets/stb_image/core/src/png.rs:656:36: replace > with >= in parse_png_file (shard 1)
* png.rs:658:51 — targets/stb_image/core/src/png.rs:658:51: replace > with >= in parse_png_file (shard 1)
* png.rs:660:43 — targets/stb_image/core/src/png.rs:660:43: replace > with >= in parse_png_file (shard 1)
* zlib.rs:63:25 — targets/stb_image/core/src/zlib.rs:63:25: replace != with == in ZHuffman::build (shard 1)
* zlib.rs:175:32 — targets/stb_image/core/src/zlib.rs:175:32: replace + with - in Bits<'_>::decode_slowpath (shard 1)
* zlib.rs:184:20 — targets/stb_image/core/src/zlib.rs:184:20: delete - in Bits<'_>::decode_slowpath (shard 1)
* zlib.rs:261:27 — targets/stb_image/core/src/zlib.rs:261:27: replace < with == in Zbuf<'a>::zexpand (shard 1)
* zlib.rs:269:22 — targets/stb_image/core/src/zlib.rs:269:22: replace > with == in Zbuf<'a>::zexpand (shard 1)
* zlib.rs:348:38 — targets/stb_image/core/src/zlib.rs:348:38: replace + with - in Zbuf<'a>::compute_huffman_codes (shard 1)
* zlib.rs:381:25 — targets/stb_image/core/src/zlib.rs:381:25: replace - with + in Zbuf<'a>::compute_huffman_codes (shard 1)
* zlib.rs:400:23 — targets/stb_image/core/src/zlib.rs:400:23: replace & with | in Zbuf<'a>::parse_uncompressed_block (shard 1)
* zlib.rs:406:18 — targets/stb_image/core/src/zlib.rs:406:18: replace < with <= in Zbuf<'a>::parse_uncompressed_block (shard 1)
* zlib.rs:413:23 — targets/stb_image/core/src/zlib.rs:413:23: replace < with > in Zbuf<'a>::parse_uncompressed_block (shard 1)
* convert.rs:78:14 — targets/stb_image/core/src/convert.rs:78:14: replace < with == in malloc_sized (shard 2)
* convert.rs:82:35 — targets/stb_image/core/src/convert.rs:82:35: replace / with % in malloc_sized (shard 2)
* convert.rs:253:56 — targets/stb_image/core/src/convert.rs:253:56: replace * with + in ldr_to_hdr (shard 2)
* convert.rs:279:70 — targets/stb_image/core/src/convert.rs:279:70: replace * with / in hdr_to_ldr (shard 2)
* png.rs:90:51 — targets/stb_image/core/src/png.rs:90:51: replace * with / in create_png_image_raw (shard 2)
* png.rs:94:18 — targets/stb_image/core/src/png.rs:94:18: replace == with != in create_png_image_raw (shard 2)
* png.rs:100:38 — targets/stb_image/core/src/png.rs:100:38: replace > with < in create_png_image_raw (shard 2)
* png.rs:122:62 — targets/stb_image/core/src/png.rs:122:62: replace * with + in create_png_image_raw (shard 2)
* png.rs:139:61 — targets/stb_image/core/src/png.rs:139:61: replace == with != in create_png_image_raw (shard 2)
* png.rs:227:55 — targets/stb_image/core/src/png.rs:227:55: replace | with ^ in create_png_image_raw (shard 2)
* png.rs:284:28 — targets/stb_image/core/src/png.rs:284:28: replace * with / in create_png_image (shard 2)
* png.rs:394:58 — targets/stb_image/core/src/png.rs:394:58: replace * with / in expand_png_palette (shard 2)
* png.rs:658:51 — targets/stb_image/core/src/png.rs:658:51: replace > with == in parse_png_file (shard 2)
* png.rs:660:43 — targets/stb_image/core/src/png.rs:660:43: replace > with == in parse_png_file (shard 2)
* zlib.rs:175:32 — targets/stb_image/core/src/zlib.rs:175:32: replace + with * in Bits<'_>::decode_slowpath (shard 2)
* zlib.rs:348:38 — targets/stb_image/core/src/zlib.rs:348:38: replace + with * in Zbuf<'a>::compute_huffman_codes (shard 2)
