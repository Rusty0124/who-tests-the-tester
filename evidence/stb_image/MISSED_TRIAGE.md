# Triage of the 210 missed mutants (PNG-slice run, `mutants_run_png`)

Classes: **(a)** test gap, **(b)** equivalent mutant (reason given), **(c)** unclear (needs a probe). Nothing is excluded from the score; no `#[mutants::skip]` or config is used. Line numbers refer to the source as mutated (current HEAD of `core/src`). This triage was made by reading the code, not by running each mutant; "(b)" claims are arguments, and Task C/D re-run will confirm or refute them.

**Why so many gaps.** The `cargo test` suite used as the mutation oracle (`harness/tests/diff_smoke.rs`) uses the *Core* subject, which (1) skips every non-PNG family as "unsupported" (`run.rs: translated(f)`), so `info.rs`/`formats.rs` code (BMP/TGA/PSD/PNM/HDR sniffers, `get16le`/`get32le`) is never compared; (2) never uses FILE mode (`allow_file` false), so `unread()` is never checked; (3) has no inputs with huge dimensions, so the `*sizes_valid` overflow guards and allocation-failure paths are never driven.

## convert.rs (106)

| function | mutants | class | reason / what is needed |
|---|---|---|---|
| `addsizes_valid` (7:5 →true) | 1 | a | overflow `a + b` never reached; needs dims whose size sum overflows i32 |
| `mul2sizes_valid` (14:5 →true; 14:14 `\|\|`→`&&`; 14:10 `<`→`==`,`<=`; 14:19 `<`→`==`,`<=`; 17:10 `==`→`!=`) | 7 | a | only reachable with negative or boundary args (0, MAX). 14:10/14:19 `<=` differ only for a/b == 0 (returns false instead of true); PNG rejects 0-pixel images earlier, so reachable only through the helper directly or other formats. Helper-level differential test against C `stbi__mul2sizes_valid` |
| `mad2sizes_valid` (24:5, 24:27), `mad3sizes_valid` (28:5, 29:9, 30:9), `mad4sizes_valid` (34:5, 35:9, 36:9, 37:9) | 10 | a | `&&`→`\|\|` and →true only differ when an intermediate product overflows; needs huge-dim PNG headers or helper-level test |
| `addints_valid` (43:5 true/false, 43:17, 43:11, 43:23, 46:14, 46:10 `==`/`>`, 46:19 `==`/`>`, 47:18, 47:30 ×2, 49:7, 49:19 ×2) | 16 | a | no caller in the PNG slice (`#[allow(dead_code)]`); used by other formats. Helper-level test |
| `addints_valid` 46:10 `<`→`<=`, 46:19 `<`→`<=` | 2 | b | line 43 already returns for differing signs, so `a==0 && b<0` / `b==0 && a<0` cannot reach line 46 |
| `mul2shorts_valid` (55:5 ×2, 56:15, 56:10, 56:20, 56:23, 59:17, 59:11, 59:23, 60:18, 60:26 ×2, 62:10 ×3, 63:18, 63:26 ×2, 65:7, 65:15 ×2) | 22 | a | no caller in the PNG slice (dead_code); used by GIF/BMP/PSD. Helper-level test |
| `malloc_sized` 78:5 →`Some(vec![])` | 1 | a | allocation-failure path never driven |
| `malloc_sized` 78:14 `<`→`<=` | 1 | c | differs only for `bytes==0`; PNG rejects 0-pixel images, other formats may reach it |
| `malloc_sized` 78:14 `<`→`==` | 1 | a | negative sizes never passed |
| `malloc_sized` 82:35 `/`→`%`, `/`→`*` | 2 | c | only changes the *capacity hint*; observable only at the OOM threshold (u8: `bytes % 1 = 0`) |
| `convert_format` 129:37 `\|\|`→`&&` | 1 | c | falls through to the same "unsupported" via the `_` arm (or `Ok` when y==0 never happens); differs only if allocation fails first. Probably equivalent for req_comp 5+ |
| `convert_format` 135:21 `==`→`!=` | 1 | a | swaps which element size gets the overflow check; needs huge dims |
| `convert_format` 140:29 `==`→`!=` | 1 | a | same (bytes formula) |
| `convert_format` 141:40 ×2, 141:27 ×2 | 4 | c | `req*x*y` only sizes the capacity hint / OOM threshold |
| `convert_format` arm (1,2) | 1 | c | PNG handles gray→gray+alpha itself (`img_out_n = img_n+1`), so unreachable from PNG; reachable from other formats. Needs a direct/other-format test |
| `convert_format` arm (3,4) | 1 | a | reachable: RGB palette image with `req_comp=4` (`pal_img_n=3`). Should have been killed by the corpus matrix; the survival suggests the PNG corpus subset does not reach it — probe |
| `vertical_flip` 238:14 `+`→`-` | 1 | c | `b + row_len > img.len()` guard is defensive (`b + row_len <= len` always for valid buffers); equivalent when the image length is consistent, differs only for a short buffer |
| `ldr_to_hdr` 251 (4: `*`→`+`,`/`) | 4 | c | capacity hint only |
| `hdr_to_ldr` 274:8, 277 ×4, 280 ×7, 284 ×3, 285 ×3, 290 ×2, 293 ×6, 296 ×3, 297 ×4 | 35 | a | `hdr_to_ldr` is only reached for HDR inputs (`stbi_load` on an `.hdr`), which is an untranslated family; not callable from the PNG slice at all. Needs an HDR-format test through the API (also via 16-bit/float requests) when HDR is compared |

## ctx.rs (41)

| function | mutants | class | reason |
|---|---|---|---|
| `unread` (168: →0/1/-1, `-`→`+`,`/`) | 5 | a | consumed only by FILE-mode seek-back; Core subject never runs FILE mode |
| `at_eof` 224:9 →true, 229:16 `delete !` | 2 | a | no PNG caller; used by other formats' loops |
| `skip` 241:14 `<`→`<=` | 1 | b | `n==0` returns at line 238, so `n<=0` ≡ `n<0` |
| `skip` 248:21 `<`→`<=` | 1 | b | `blen==n` gives the same final position; extra `s.skip(0)` is a no-op unless the callback counts calls |
| `getn_extend` 264:38 `-`→`+` | 1 | c | `try_reserve` amount, capacity only (OOM threshold) |
| `getn` (287 ×2, 289 ×2, 290 ×3, 294 ×3, 296 ×2, 297 ×2, 300 ×3, 301 ×2, 302 ×2) | 19 | a | `getn` has no PNG caller (PNG uses `getn_extend`); used by other formats. Needs a direct/other-format test. 290:21 `<`→`<=` is probably (b) (equal-length case yields the same state) |
| `get16le` (323:9 →1, 324:11 ×2, 324:35 `<<`→`>>`), `get32le` (329:9 ×2, 330:48) | 7 | a | used only by BMP/TGA/PSD/PIC/GIF info and loaders; non-PNG families are skipped by the harness |
| `bytes_read_so_far` (335:9 ×3) | 3 | a | no caller in the translated slice at all (BMP needs it); dead code today |

## png.rs (37), zlib.rs (24), lib.rs (2)

| item | mutants | class | reason |
|---|---|---|---|
| lib.rs `_keep` | 1 | b | dead-code silencer, no behavior |
| lib.rs `is_hdr` →false | 1 | a | no HDR input in the compared set |
| png `paeth` 30:19, 31:19 `<`→`<=` | 2 | b | `if a<b {a} else {b}`: when equal both branches give the same value |
| png 94:18 `depth==16` (alloc selection), 337:18 | 2 | b/c | 94: capacity selection only; 337: branch on a path commented "cannot happen for a valid image" (unreachable) |
| png 84:30 ×2 (`output_bytes`), 266:27 ×2 (`out_bytes`) | 4 | a | feed the `mad3sizes_valid` overflow check; need huge-dim IHDR |
| png 90 ×4, 122 ×2, 284 ×2, 394 ×2 | 10 | c | capacity hints (`try_vec`/`malloc_sized` sizes); observable only at the OOM threshold |
| png 100:22 `\|\|`→`&&`, 100:38 ×3 | 4 | c | OOM-detection condition (`capacity()==0`); needs allocation failure |
| png 139:61 `j&1==0`→`!=` | 1 | b | the two filter rows are used symmetrically; swapping their roles from row 0 changes nothing (both start zeroed) |
| png 227:55 `\|`→`^` | 1 | b | `(a<<8) \| b` with `b<256`: bit ranges disjoint |
| png 265:31 `==`→`!=` | 1 | a | bytes-per-sample for the deinterlace overflow check; needs huge dims |
| png 557:70, 563:53 ×2 | 3 | a | `1<<30 / x / n < y` boundary; needs an IHDR with `x*y*n == 2^30` exactly (info and load) |
| png 650:29 ×2 | 2 | a | `c_length > 1<<30` boundary ("IDAT size limit"); needs a chunk with length exactly 2^30 and ±1 |
| png 656:36, 658:51 ×3, 660:43 ×2 | 6 | b | `idata_limit` only decides the `Vec` reserve; data copied via `getn_extend` regardless. (658 `==`/`>=` also give 4096 at equality) |
| png 684:84 `/`→`%` | 1 | b | `bpl` only seeds the zlib *initial size* (capacity); output unchanged |
| zlib 63:25 `!=`→`==` | 1 | a | over-subscribed Huffman table check; need such a table (hand-built deflate header) |
| zlib 75:39 `\|`→`^` | 1 | b | `(s<<9)\|i`, `i<512` disjoint bits |
| zlib 175:32 ×2 | 2 | c | start index of slow-path search; probably (b) because a fast-table miss implies `k >= maxcode[<=9]` |
| zlib 184:20, 188:20 `delete -` (`-1`→`1`) | 2 | c | "corrupt" returns; reachable only with inconsistent canonical tables; need over/under-subscribed tables |
| zlib 261:27 ×2, 269:22 ×2 | 4 | c | u32 boundary (≥ 2 GiB outputs); not practical to test |
| zlib 264:18 `==`→`!=` | 1 | a | `limit==0` deliberate-fix path (C loops forever); needs `initial_size==0` on an expandable buffer |
| zlib 268:37 `>`→`>=` | 1 | b | growth at exact fit only changes capacity |
| zlib 272:19 `*=`→`+=` | 1 | b | `limit += 2`-style growth only changes iteration count |
| zlib 348:43, 348:38 ×2 | 3 | b | array padding; only needs length ≥ 318 (`ntot ≤ 286+32`) |
| zlib 381:25 `-`→`+` | 1 | b | later check `n != ntot` yields the same "bad codelengths" |
| zlib 400:23 `&`→`\|` | 1 | b | `(num_bits\|7) != 0` always true → discard of `num_bits & 7` bits (zero when aligned) |
| zlib 400:23 `&`→`^` | 1 | a | skips the discard when `num_bits == 7`; need a stored block at that bit position |
| zlib 406:18 `<`→`<=` | 1 | b | `code_buffer` is 32-bit, so `k ≤ 4 < 8` |
| zlib 413:23 `<`→`>` | 1 | b | after alignment `num_bits` is a non-negative multiple of 8 |
| zlib 429:33 `>`→`>=` | 1 | a | exact fit in a *non-expandable* buffer would wrongly error; needs a `zlib_decode_buffer` test with stored block filling the buffer exactly |
| zlib 505:21 `<`→`==` | 1 | b | negative size → huge `usize` → allocation fails → `None` anyway |
| zlib 505:21 `<`→`<=` | 1 | a | `initial_size == 0` (harness uses ≥ 1 for OP_ZLIB) |

## Tally

| class | convert.rs | ctx.rs | png/zlib/lib |
|---|---|---|---|
| a (gap) | ~84 | ~37 | ~19 |
| b (equivalent) | 2 | 2 | ~22 |
| c (unclear) | ~20 | 2 | ~22 |

Counts are approximate where a row mixes classes. **The headline:** roughly 120 of the 147 convert/ctx survivors are test gaps caused by harness *scope* (non-PNG families skipped, no FILE mode, no huge dims, helper functions with no PNG caller), not by weak PNG comparison. A minority are real equivalents, and 20+ are capacity-hint mutants that can only be told apart at an allocation-failure threshold.

## Post-A2 corrections (after Task C and the re-run)
* Convert/ctx survivors fell from 147 to 25 (list and reasons in `MUTATION_REPORT.md`). Triage predictions that held: the "gap" classes (size helpers, `addints`/`mul2shorts`, `getn`, `get16le/get32le`, `unread`, `bytes_read_so_far`, `at_eof`, `hdr_to_ldr` body, the `(1,2)` and `(3,4)` `convert_format` arms) were all killed by the new differential ops. Predicted-equivalent items that are still alive: `skip` 241/248, `addints` 46:x, `hdr_to_ldr` clamp boundaries, and the capacity-hint group.
* Corrections to what the triage claimed: (3,4) was marked "reachable via palette + req_comp=4"; it is not reachable from PNG (the survivor was a pure harness-scope gap and the direct `convert_format` differential kills it). `malloc_sized` `<→==` was marked (a) and is in fact equivalent (b).
* New facts learned while building the tests: F-3 (`psd_is16` is bug-compatible with `STBI_NOTUSED(sizeof)`) and F-4 (`convert_format` overflow panic) are in FINDINGS.md.
* png.rs / zlib.rs / lib.rs survivors were not re-run; the classifications above for those files are unverified by mutation.
