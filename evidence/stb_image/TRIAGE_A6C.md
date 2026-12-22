# A6c MISSED triage — 64 mutants (59 `info.rs`, 5 `formats.rs`)

Date: 2026-10-14. Source: `evidence/stb_image/mutants_run_a6c/mutants.out/missed.txt`.
Done while `MEASUREMENT_LOCK` is on (core/src, harness, `cargo mutants` frozen): **no mutant was applied, no harness
file was touched, no score changes.** Every "kills" column below is a prediction from reading the code. It is **not**
an executed kill. The C outcome of every proposed vector **was** executed: `proposals/a6c_vectors_c_oracle.txt`
(upstream `stb_image.h`, `-O2 -fwrapv -DSTBI_NO_SIMD`). The unmutated Rust core agrees with the C on all 45 vectors
(`proposals/a6c_vectors_rust_unmutated.txt`, memory mode, family/ret/x/y/comp).

## Counts

| class | n | meaning |
|---|---|---|
| K | 53 | real gap, cheap to kill (48 `info.rs` + 5 `formats.rs`) |
| E | 11 | equivalent in this crate (argument per row) |
| G | 0 | |
| D | 0 | |
| C | 0 | |

## What the test suite actually exercises

cargo-mutants judges with `harness/tests/diff_smoke.rs`. There, `all_family_headers_match_c` runs `headers` with
`cases: 30_000`, which is `cases/2` = **15 000** header requests (`driver.rs::headers`), not the ~200k of the evidence run.
Each family gets 1/8 of them (`internal.rs::header_input`, about 1 875 each). The misses come from structure, not from
the case count. Most of the generator branches emit random bytes after the magic, and the checks below need exact
multi-byte values:

| family | gate never passed | P(per case of that family), from `header_input` | expected hits / test run |
|---|---|---|---|
| BMP | `hsz` (u32 at 14) valid needs bytes 15..17 = 0 (≈0.336³) **and** `planes` (u16 at 26) == 1 needs byte26 = 1 (2/3·1/256), byte27 = 0 | ≈ 0.74 · 0.75 · 0.625 · 0.038 · 8.7e-4 ≈ 1.1e-5 | ≈ 0.02 (≈ 0.3 in a 200k run) |
| PIC | `"PICT"` at offset 88 (needed by `pic_test`) | ≈ 2^-32 | 0 |
| PIC | packet `size` byte == 8, `chained`, ≥ 1 trailing byte, length ≥ 109 | ≈ 0.125 · 1/384 · 0.34 ≈ 1e-4 | ≈ 0.2 |
| TGA | width or height exactly 1 (u16 LE = 0x0001) | ≈ 8.7e-4 × rest-valid | ≈ 0.3 |
| TGA | colormapped: palette entry size (byte 7) ∈ {8,15,16,24,32} | ≈ 1/3 · 1/4 · 5/384 · 2/7 ≈ 3e-4 | ≈ 0.6, and that only passes, with no 8-vs-16 index contrast |
| HDR | a header line of exactly 1023 bytes (token buffer limit) | 0 (lines are < 40 bytes) | 0 |
| HDR | whitespace other than one space before the `-Y`/`+X` numbers | only a digit `'0'`→`' '` bit flip, ≈ 1e-5 | ≈ 0 |

So the BMP DIB header after `planes` (bpp, compression, bitfield masks, V4/V5) is **never parsed** in the mutation
test. The same holds for the PIC success path, the PIC family tag, TGA dimension 1, colormapped TGA, and long HDR lines.

## E arguments (each checkable by grep)

* **mr/mg/mb defaults are dead stores.** In `core/src`, `BmpData.mr/mg/mb` are only read at `info.rs:116`
  (`grep -rn '\.mr\b\|\.mg\b\|\.mb\b' core/src`). That read is in the `compress == 3` branch and comes right after
  `mr/mg/mb` were loaded from the file at lines 111–113. Values written by `bmp_set_mask_defaults` (lines 30–36, 41–43)
  are never read: `bmp_info` reads only `bpp` and `ma`, and the BMP *loader* is untranslated
  (`formats::load_untranslated`). Note: this becomes **K** as soon as the BMP loader is translated.
* **`extra_read` and `all_a` are never read.** `grep -rn 'extra_read\|all_a' core/src` finds only writes (lines 19, 38,
  66, 114, 154). Same caveat: the BMP loader.
* **GIF `w`/`h > MAX_DIMENSIONS`.** `w`/`h` come from `Ctx::get16le` (`ctx.rs:322`: `get8 + (get8 << 8)`, range
  0..=65535), so `w as u32 <= 65535 < 1<<24 = MAX_DIMENSIONS`. `>`, `>=` and `==` against 1<<24 are false for every
  reachable value. Upstream has the same unreachable guard (16-bit fields vs `STBI_MAX_DIMENSIONS` default 1<<24).

## Per-mutant table

Vector IDs refer to `proposals/a6c_vectors.py`. C outcome: `proposals/a6c_vectors_c_oracle.txt`.

| # | mutant | class | why (mutant behaviour on the kill vector vs C) | input class / kill vector |
|---|---|---|---|---|
| 1 | formats.rs:95:5 `pic_test_core -> false` | K | `family` C=4 (pic), Rust=9; family is compared for queries (`compare.rs:8`) | PIC with `"PICT"` at 88 — P01 |
| 2 | formats.rs:91:5 `pic_is4 -> false` | K | only caller is `pic_test_core` (`pic_info` uses its own closure) → same as #1 | P01 |
| 3 | formats.rs:172:22 `< → <=` tga_test_inner | K | width 1: family C=8, mutant 9 | TGA w=1 — T01, T03 |
| 4 | formats.rs:105:5 `pic_test -> false` | K | as #1 | P01 |
| 5 | formats.rs:175:22 `< → <=` tga_test_inner | K | height 1: family 8 vs 9 | TGA h=1 — T02, T03 |
| 6 | info.rs:25:5 `bmp_set_mask_defaults -> true` | K | body gone → `ma` stays 0 for 32 bpp → comp 3, C 4 | V3 32bpp BI_RGB — B01, B17 |
| 7 | info.rs:25:5 `bmp_set_mask_defaults -> false` | K | as #6 (return value unused at both call sites) | B01 |
| 8 | info.rs:25:17 `== → !=` | K | `compress==0` now returns early → no `ma` → comp 3 vs 4 | B01; V4 also B12 |
| 9 | info.rs:28:17 `== → !=` | K | compress 0 skips defaults → comp 3 vs 4 | B01, B12 |
| 10 | info.rs:29:21 `== → !=` | K | 32 bpp takes the 16-bpp branch, `ma` not set → 3 vs 4 | B01 |
| 11 | info.rs:30:29 `<< → >>` (mr, 16 bpp) | E | dead store (see E arguments) | — |
| 12 | info.rs:31:29 `<< → >>` (mg, 16 bpp) | E | dead store | — |
| 13 | info.rs:33:28 `== → !=` | K | 32 bpp → else branch, `ma`=0 → 3 vs 4 (and 16 bpp → `ma` set → 4 vs 3, B18) | B01, B18 |
| 14 | info.rs:34:31 `<< → >>` (mr, 32 bpp) | E | dead store | — |
| 15 | info.rs:35:31 `<< → >>` (mg, 32 bpp) | E | dead store | — |
| 16 | info.rs:37:31 `<< → >>` (ma) | K | `ma` = 0xff>>24 = 0 → comp 3 vs 4 | B01 |
| 17 | info.rs:67:20 `< → ==` | K | offset 0 rejected (C: ok); offset −1 accepted (C: fail) | B02, B16 |
| 18 | info.rs:67:20 `< → <=` | K | offset 0 rejected, C ret=1 | B02 |
| 19 | info.rs:84:12 `!= → ==` | K | V3 skips compression → 32bpp comp 3 vs 4; OS/2 (hsz 12) reads V3 fields → fails at 125, C ok | B01, B15 |
| 20 | info.rs:86:26 `\|\| → &&` | K | RLE (compress 1) 24 bpp no longer rejected → ret 1, C 0 | B03 |
| 21 | info.rs:92:38 `!= → ==` | K | BI_BITFIELDS with 24 bpp accepted → ret 1, C 0 | B04 |
| 22 | info.rs:92:56 `!= → ==` | K | 24 bpp accepted (ret 1 vs 0); also 32 bpp BITFIELDS with distinct masks rejected (C ok; not in the vector set) | B04 |
| 23 | info.rs:100:29 `== → !=` | K | hsz 40 routed to V4 branch → "bad BMP", C ok | B02, B01 |
| 24 | info.rs:107:31 `\|\| → &&` | K | mask block never entered → 32bpp comp 3 vs 4 | B01 |
| 25 | info.rs:107:25 `== → !=` | K | 16bpp BITFIELDS with equal masks skips the check → ret 1, C 0 | B05 |
| 26 | info.rs:107:43 `== → !=` | K | 32 bpp skips mask block → comp 3 vs 4; or equal-mask 32bpp → ret 1 vs 0 | B01, B06 |
| 27 | info.rs:108:29 `== → !=` | K | BI_RGB 32 bpp → "bad BMP", C ok comp 4 | B01 |
| 28 | info.rs:110:36 `== → !=` | K | BITFIELDS 16 bpp distinct masks → "bad BMP", C ok | B07 |
| 29 | info.rs:114:37 `+= → -=` | E | `extra_read` never read | — |
| 30 | info.rs:114:37 `+= → *=` | E | `extra_read` never read | — |
| 31 | info.rs:116:43 `&& → \|\|` | K | r==g≠b (or r≠g==b) rejected, C ok | B08, B09 |
| 32 | info.rs:116:32 `== → !=` | K | all-equal accepted (C rejects); r≠g==b rejected (C ok) | B05, B09 |
| 33 | info.rs:116:54 `== → !=` | K | all-equal accepted; r==g≠b rejected | B05, B08 |
| 34 | info.rs:125:27 `&& → \|\|` | K | every V4/V5 rejected | B10, B11 |
| 35 | info.rs:125:20 `!= → ==` | K | hsz 108 rejected | B10 |
| 36 | info.rs:125:34 `!= → ==` | K | hsz 124 rejected | B11 |
| 37 | info.rs:132:25 `!= → ==` | K | V4 BI_RGB 32bpp keeps file `ma`=0 → comp 3 vs 4 | B12 |
| 38 | info.rs:140:20 `== → !=` | K | V5 skips / V4 reads the 16-byte tail. Only visible as **callback-mode `src_pos`**: C consumed 256 (B13) / 128 (B13b); mutant ≈ 128 / 256 | B13, B13b, B11 in MODE_CB |
| 39 | info.rs:154:9 delete `all_a` init | E | `all_a` never read | — |
| 40 | info.rs:163:43 `&& → \|\|` | K | 32bpp `ma`=0xff000000 → comp 3 vs 4 | B01 |
| 41 | info.rs:163:37 `== → !=` | K | same → 3 vs 4 | B01 |
| 42 | info.rs:163:54 `== → !=` | K | **not E**: 24 bpp with `ma`=0xff000000 is reachable via V4 with an unknown **negative** compression value (passes `==1/2`, `>=4`, `==3`; `bmp_set_mask_defaults` then returns false without touching the file masks). C comp 3, mutant 4 | B14 (C=3), B14b (C=4) |
| 43 | info.rs:226:14 `< → <=` tga_info | K | width 1 rejected, C ok | T01, T03 |
| 44 | info.rs:231:14 `< → <=` tga_info | K | height 1 rejected | T02, T03 |
| 45 | info.rs:238:36 `&& → \|\|` | K | every colormapped TGA rejected | T04, T05 |
| 46 | info.rs:238:31 `!= → ==` | K | 8-bit index rejected | T04, T07 |
| 47 | info.rs:238:58 `!= → ==` | K | 16-bit index rejected; 24-bit index accepted (C: rejects) | T05, T06 |
| 48 | info.rs:339:32 `< → <=` pic_info | K | `y == (1<<28)/x` rejected, C ok | P04 (65535×4096), P04b (4097×65520) |
| 49 | info.rs:350:21 `+= → *=` | K | packet counter stuck at 0 → 10-packet cap gone → 10 chained + 1 end: ret 1, C 0 | P05 (and P06 = 9+1 as the C-ok control) |
| 50 | info.rs:355:18 `\|= → &=` | K | `act_comp` stays 0 → comp 3, C 4 | P01, P03 |
| 51 | info.rs:364:20 `== → !=` | K | doesn't stop at the unchained packet, reads trailing zeros (size 0) → ret 0, C 1 | P01, P02 |
| 52 | info.rs:368:44 `!= → ==` | K | comp 3/4 swapped on any successful PIC | P01, P02 |
| 53 | info.rs:368:37 `& → \|` | K | always 4; RGB-only gives C 3 | P02 |
| 54 | info.rs:368:37 `& → ^` | K | 0xE0 → 4 (C 3); 0x10 → 3 (C 4) | P02, P03 |
| 55 | info.rs:392:17 `> → ==` gif | E | `w` ≤ 65535 < 1<<24 | — |
| 56 | info.rs:392:17 `> → >=` gif | E | same | — |
| 57 | info.rs:395:17 `> → ==` gif | E | same (`h`) | — |
| 58 | info.rs:395:17 `> → >=` gif | E | same | — |
| 59 | info.rs:429:33 `&& → \|\|` hdr_gettoken | K | flush loop short-circuits without reading → **hang** on any ≥1023-byte line (killed by timeout) | H01_line1023 |
| 60 | info.rs:429:19 delete `!` | K | flush skipped. Exact-1023 line: the `\n` is left behind, the next token is empty, the header ends before FORMAT → ret 0, C 1. 1023+`FORMAT…` suffix: ret 1, C 0 | H01_line1023, H02 |
| 61 | info.rs:429:47 `!= → ==` | K | flush eats `\n` **and** the `F` of the next line → FORMAT not recognised → ret 0, C 1 | H01_line1023 |
| 62 | info.rs:444:13 `< → >` strtol10 | K | leading whitespace not skipped → `-Y  3`: no conversion, `+X` not found → ret 0, C 1 (C `strtol` skips isspace) | H03, H04, H05 |
| 63 | info.rs:445:11 `+= → -=` | K | `0 - 1` on usize → panic (fastcheck has overflow-checks on) → `rust_panic` assertion | H03 |
| 64 | info.rs:445:11 `+= → *=` | K | `i` stays 0 → infinite loop on leading whitespace → timeout | H03 |

## Missing input classes, ranked by mutants killed

1. **Structurally valid BMP DIB headers** (`planes == 1`, valid `hsz`): 31 K. Sub-axes: hsz ∈ {12, 40, 56, 108, 124};
   bpp ∈ {16, 24, 32, other}; compression ∈ {0, 1, 2, 3, ≥4, **negative**}; bitfield masks {distinct, r==g≠b, r≠g==b,
   all equal}; V4 file alpha mask {0, 0xff000000, other}; data offset {0, −1, normal}; total length > 128 in callback
   mode (V4/V5 tail consumption).
2. **PIC**: the `"PICT"` tag at 88 (3 K, family detection) and a well-formed packet chain (7 K): channel bits
   {0x10 only, 0xE0, 0xF0}, chain length {1, 9+1, 10+1}, dims on the `(1<<28)/x == y` boundary.
3. **HDR header-line length at the 1023-byte token limit** (3 K) and **isspace before the resolution numbers** (3 K).
4. **TGA dimension 1** (4 K) and **colormapped TGA with a valid palette entry size**, index bpp {8, 16, 24} (3 K).

Concrete proposals: `proposals/A6C_HEADER_GENERATORS.md`.
