# A6f steps 1-2: fixed header vectors + structured generators (verification)

Date: 2026-10-15. Revision: harness commit `a199401` (on top of `b433242`), on the `f129525` A6f pre-registration.

Scope: **steps 1 and 2 of A6f only**, harness only. Step 3 (the differential run with the new generators) and step 4
(the mutation re-run of the 109 survivors) are not run here; a divergence found by step 3 is worth more than any score
movement and is the parent phase's call. Nothing under `targets/stb_image/core/src`, `verimun-diff/`, `tools/`, `BENCHMARK.md`
or any evidence threshold was touched. The measurement lock was released for this work by the parent and is restored by
the parent.

## 1. What was implemented

Files (harness only, `cargo fmt --all -- --check` clean, `cargo clippy --workspace --all-targets -q -- -D warnings` clean):

* `targets/stb_image/harness/src/internal.rs`
  * `header_fixed_vectors() -> Vec<(&'static str, Vec<u8>)>`: the 45 vectors of
    `evidence/stb_image/proposals/a6c_vectors.py`, ported with the same builders (`bmp`, `tga`, `pic`, HDR strings) and
    the same names, plus the 677-byte `jpeg_dht_stale_fast_ac.jpg` of `proposals/EQUIV_SPOTCHECK.md` section 3 as
    `J01_dht_stale_fast_ac`. Deterministic, no RNG.
  * `header_input` raises `rng.below(8)` to `rng.below(12)` and adds the `A6C_HEADER_GENERATORS.md` Part B branches
    `8..=11`: structured BMP (`planes == 1` always, hsz/bpp/compression/masks/offset from the boundary sets), TGA
    (dimensions from {0,1,2,random}, colormapped half the time with a valid palette entry size), PIC (the `PICT` tag,
    dims around the `(1 << 28) / x` boundary, a 1..=12 packet chain with size 8), HDR (lines around the 1023-byte
    token limit, `isspace` variants before the numbers). Existing seeds therefore produce different header streams -
    recorded in the amendment and here.
* `targets/stb_image/harness/src/driver.rs`: the `header_fixed` command (all 46 vectors x {`info`,`is16`,`is_hdr`} x
  {`mem`, `cb[]`, `cb[1]`, `cb[7]`} = 552, plus the JPEG vector through `load8` in the same four configurations = 4).
  The JPEG vector needs a *load*: `Huffman::build_fast_ac` is called from the DHT handler during the header scan, but
  `fast_ac` is only *read* while decoding entropy data, so no header op can see `jpeg.rs:98:21` (EQUIV_SPOTCHECK section 3
  diverges on the first `load8` request). The `jpegprefix` command sweeps every prefix (step 1) of the smallest corpus
  JPEGs, capped at a 20 000-byte file budget (A6d G-A; see section 5 for the measured cost in both trees).
* `targets/stb_image/harness/src/jpeggen.rs`: the A6d G-B..G-E modes as spec flags, plus the matching mutator branch:
  * G-B `full_dht`: one DHT is widened to `n == 256` symbols (the `k` emitted symbols keep the first `k` codes of
    length 8, the `256 - k` fillers take length 9 - a valid prefix code), so the last symbol slot `values[255]` is
    written. Targets `jpeg.rs:279:26` (`n > 256`).
  * G-C `succ_extreme`: progressive `succ_high` / `succ_low` drawn from {0,1,12,13,14,15} (13 accepted, 14/15
    rejected), plus a baseline SOS with non-zero succ fields. Targets `jpeg.rs:1100:35` and the non-progressive
    branch at 1109.
  * G-D `ref_drain`: dense coefficient blocks (every AC coefficient `|v| >= 2`) with a full-band first AC scan and a
    refinement scan; the refinement emits only correction bits, so it becomes a single EOB run and the decoder walks the
    whole band in the `eob_run` path, one `get_bit` per coefficient (`decode_block_prog_ac`, `r = 64` path). Targets
    `jpeg.rs:620:27` (`code_bits < 1` in `get_bit`).
  * G-E `short_segments`: minimum-length COM/APPn segments (`FF FE 00 02` / `FF E0 00 02`), and the mutator now sets a
    COM/APPn length field to exactly 2 explicitly instead of relying on a delta. Targets `jpeg.rs:305:18` (`l < 2`).
  * G-A (prefix sweep) is a test-level change, not a generator one; G-F and G-G are out of scope.
* `targets/stb_image/harness/tests/diff_smoke.rs`: `header_fixed_vectors_match_c` (`min_compared` 556, measured exactly
  556) and `jpeg_prefixes_match_c` (`min_compared` 70 000).

## 2. Unmutated build + test

```
$ cargo test --profile fastcheck -p stb_image-harness -p stb_image-core
```

Raw tail of the run on the committed revision (`/tmp/a6f_full2.log`):

```
     Running tests/diff_smoke.rs (target/fastcheck/deps/diff_smoke-fe2c3f08024b927e)

running 14 tests
test convert_format_matches_c ... ok
test header_fixed_vectors_match_c ... ok
test ctx_primitives_match_c ... ok
test zlib_streams_match_c ... ok
test zlib_block_alignment_and_exact_fit_match_c ... ok
test hdr_ldr_conversion_matches_c ... ok
test all_family_headers_match_c ... ok
test generated_and_mutated_pngs_match_c ... ok
test size_helpers_match_c ... ok
test jpeg_prefixes_match_c ... ok
test boundary_dimensions_match_c ... ok
test generated_and_mutated_jpegs_match_scalar_c ... ok
test corpus_matches_c has been running for over 60 seconds
test truncations_match_c has been running for over 60 seconds
test truncations_match_c ... ok
test corpus_matches_c ... ok

test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 255.49s

     Running tests/harness_checks.rs (target/fastcheck/deps/harness_checks-8f2c4c7ec4a6705a)

running 5 tests
test uninit_exclusion_is_limited_to_the_uninitialised_bytes ... ok
test join_all_accepts_clean_threads ... ok
test panicking_worker_thread_fails_the_run - should panic ... ok
test translated_matches_core_family_table ... ok
test panic_inside_driver_parallel_fails_the_run - should panic ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests stb_image_core

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests sbh

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s


real	4m16.279s
user	0m53.412s
sys	0m47.409s
EXIT=0
```

Before the change (baseline tree, `b433242`): `real 4m8.460s`, `EXIT=0`, all 12 diff_smoke tests ok.

Per-command statistics for the two new tests on the committed build:

```
$ ./target/fastcheck/sbdiff header_fixed --threads 4 --label a6f
== header_fixed (Core) 0.1s
family        cases   compared unsupported DIVERG  c_crash uninit_dep  PANIC
bmp             240        240           0      0        0       0/15      0
hdr             120        120           0      0        0        0/7      0
jpeg             16         16           0      0        0        0/1      0
pic              84         84           0      0        0       0/5      0
tga              72         72           0      0        0       0/4      0
unknown          24         24           0      0        0       0/2      0
  counter jpeg_c_compared_sse2_vs_scalar = 16
total 0.1s  OK: zero divergences, zero Rust panics

$ ./target/fastcheck/sbdiff jpegprefix --threads 4 --label a6f
== jpegprefix (Core) 4.9s
family        cases   compared unsupported DIVERG  c_crash uninit_dep  PANIC
jpeg          97940      97940           0      0        0   995/6118      0
unknown         680        272         408      0        0       0/18      0
  counter jpeg_c_compared_sse2_vs_scalar = 97940
  counter jpeg_c_sse2_differs_from_scalar = 149
total 4.9s  OK: zero divergences, zero Rust panics
```

`header_fixed` is exactly the predicted 556 comparisons (46 x 12 + 4). `jpegprefix` is 97 940 compared in the measured
tree; the `jpeg_c_sse2_differs_from_scalar` counter is the documented SSE2-vs-scalar C difference on these prefixes, not
a divergence.

## 3. The Rust builders are byte-identical to `a6c_vectors.py`

The port is only a port if the bytes match, so the vectors were dumped from Rust (scratch-only test file, not committed)
and compared file by file with the Python generator output:

```
$ SB_DUMP_DIR=/tmp/a6f_rust_vecs cargo test --profile fastcheck -p stb_image-harness --test dump_vectors -- --nocapture
dumped 46 vectors to /tmp/a6f_rust_vecs
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
$ python3 evidence/stb_image/proposals/a6c_vectors.py /tmp/a6c_vecs
45 vectors
python vectors: 45, rust vectors: 46, byte mismatches: 0
J01 (JPEG kill vector): ab18a64c2cf99afa598f25276d16b3c9db8fb5ed748f772c3c0e13f075e0d112 677 bytes
source file:            ab18a64c2cf99afa598f25276d16b3c9db8fb5ed748f772c3c0e13f075e0d112
```

All 45 shared names are `cmp`-identical; `J01_dht_stale_fast_ac.bin` is byte-identical to
`~/.cache/equiv-spotcheck/probe/inputs/jpeg_dht_stale_fast_ac.jpg` (677 B, sha256 `ab18a64c...`).

## 4. Kill demonstrations (scratch tree outside the repository)

Scratch tree `~/.cache/a6f-scratch` = the repository working tree without `target/`, `build/`, `evidence/` and
`.git`; its four harness files hash-match the committed revision (checked before the runs):

```
src/internal.rs repo=cf8c3539c56adce3 scratch=cf8c3539c56adce3
src/driver.rs repo=2e1644b6d5d80573 scratch=2e1644b6d5d80573
src/jpeggen.rs repo=95869a1f216fb5f6 scratch=95869a1f216fb5f6
tests/diff_smoke.rs repo=c5c8c61028ad4e4f scratch=c5c8c61028ad4e4f
```

Each mutant is applied by `/tmp/a6f_mutate.py <file> <line> <col> <old> <new>`, which refuses to write unless the exact
token is at that line and column, and is reverted by copying the file back from `pristine/` (hashes below). Every run
recompiles `stb_image-core` (no stale binary), and the test is the whole `header_fixed_vectors_match_c` test, not a
subset.

Pristine core hashes: `info.rs sha256 b1e57a30c9593537...`, `formats.rs da62f8db6f2d3422...`,
`jpeg.rs d9ca8b3c4594c1d3...`.

```
$ cargo test --profile fastcheck -p stb_image-harness --test diff_smoke header_fixed_vectors_match_c   # unmutated
--- unmutated: test_rc=0
   Compiling stb_image-core v0.1.0 (~/.cache/a6f-scratch/targets/stb_image/core)
test header_fixed_vectors_match_c ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 13 filtered out; finished in 0.02s
```

### 4.1 `targets/stb_image/core/src/info.rs:25:17` - replace `==` with `!=` in `bmp_set_mask_defaults` (BMP mask defaults)

```
$ python3 /tmp/a6f_mutate.py targets/stb_image/core/src/info.rs 25 17 "==" "!="
APPLIED targets/stb_image/core/src/info.rs:25:17  '==' -> '!='
  before:     if compress == 3 {
  after :     if compress != 3 {
$ cargo test --profile fastcheck -p stb_image-harness --test diff_smoke header_fixed_vectors_match_c
--- m_info25: test_rc=101
   Compiling stb_image-core v0.1.0 (~/.cache/a6f-scratch/targets/stb_image/core)
test header_fixed_vectors_match_c ... FAILED
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 13 filtered out; finished in 0.01s
error: test failed, to rerun pass `-p stb_image-harness --test diff_smoke`

---- header_fixed_vectors_match_c stdout ----

thread 'header_fixed_vectors_match_c' (3923704) panicked at targets/stb_image/harness/tests/diff_smoke.rs:30:5:
assertion `left == right` failed: header_fixed: divergences: ["bmp | op=info req_comp=0 flip=false unprem=false iphone=false mode=mem sched=[] aux=0 aux2=0 len=118 | file=div_bmp_8a429f32f4e632b7_1.bin | comp c=4 rust=3"]
  left: 1
 right: 0
```

Vector `B01_v3_bpp32_c0` (118 bytes): the C reports `comp=4` (the 32bpp mask defaults set `ma`), the mutant returns
`comp=3` because `compress != 3` makes the function return before setting any mask.

### 4.2 `targets/stb_image/core/src/formats.rs:172:22` - replace `<` with `==` in `tga_test_inner` (TGA dimension 1)

```
$ python3 /tmp/a6f_mutate.py targets/stb_image/core/src/formats.rs 172 22 "<" "=="
APPLIED targets/stb_image/core/src/formats.rs:172:22  '<' -> '=='
  before:     if ctx.get16le() < 1 {
  after :     if ctx.get16le() == 1 {
$ cargo test --profile fastcheck -p stb_image-harness --test diff_smoke header_fixed_vectors_match_c
--- m_formats172: test_rc=101
   Compiling stb_image-core v0.1.0 (~/.cache/a6f-scratch/targets/stb_image/core)
test header_fixed_vectors_match_c ... FAILED
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 13 filtered out; finished in 0.02s
error: test failed, to rerun pass `-p stb_image-harness --test diff_smoke`

---- header_fixed_vectors_match_c stdout ----

thread 'header_fixed_vectors_match_c' (3923968) panicked at targets/stb_image/harness/tests/diff_smoke.rs:30:5:
assertion `left == right` failed: header_fixed: divergences: ["tga | op=info req_comp=0 flip=false unprem=false iphone=false mode=mem sched=[] aux=0 aux2=0 len=82 | file=div_tga_b0a32b3e88a1280b_1.bin | family c=8 rust=9"]
  left: 1
 right: 0
```

Vector `T01_rgb24_w1` (82 bytes): the C detects TGA (family 8), the mutant rejects width 1 and lands on family 9.

### 4.3 `targets/stb_image/core/src/jpeg.rs:98:21` - replace `<` with `==` in `Huffman::build_fast_ac` (the JPEG one)

```
$ python3 /tmp/a6f_mutate.py targets/stb_image/core/src/jpeg.rs 98 21 "<" "=="
APPLIED targets/stb_image/core/src/jpeg.rs:98:21  '<' -> '=='
  before:             if fast < 255 {
  after :             if fast == 255 {
$ cargo test --profile fastcheck -p stb_image-harness --test diff_smoke header_fixed_vectors_match_c
--- m_jpeg98: test_rc=101
   Compiling stb_image-core v0.1.0 (~/.cache/a6f-scratch/targets/stb_image/core)
test header_fixed_vectors_match_c ... FAILED
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 13 filtered out; finished in 0.03s
error: test failed, to rerun pass `-p stb_image-harness --test diff_smoke`

---- header_fixed_vectors_match_c stdout ----

thread 'header_fixed_vectors_match_c' (3924240) panicked at targets/stb_image/harness/tests/diff_smoke.rs:30:5:
assertion `left == right` failed: header_fixed: divergences: ["jpeg | op=load8 req_comp=0 flip=false unprem=false iphone=false mode=mem sched=[] aux=0 aux2=0 len=677 | file=div_jpeg_21522f17107d2842_1.bin | null_result c=true rust=false; x c=-12345 rust=8; y c=-12345 rust=8; comp c=-12345 rust=1; failure_reason c=Some(\"bad huffman code\") rust=Some(\"bad png sig\"); pixels len c=0 rust=64 first_diff=None hash c=cbf29ce484222325 rust=f906f6dd67750825"]
  left: 1
 right: 0
```

The `load8` request on `J01_dht_stale_fast_ac` reproduces EQUIV_SPOTCHECK section 3 exactly (same 677-byte input, same
C/Rust split). The header ops in the same test agree with the C under this mutant, which is why the vector is also run
through `load8`.

All three mutants were reverted with `pristine/` copies after the run; the commit contains no mutation.

## 5. Not implemented / caveats

* **G-A cost depends on the tree.** With `build/stb_image/gen_corpus` present (the measured tree) the 20 000-byte
  budget takes the ~80 smallest generated JPEGs: 97 940 compared in 2.7-4.9 s. In a tree without that directory (a
  fresh clone, e.g. the scratch tree) the budget instead covers the three ~5 KB libjpeg-turbo images: 83 245 compared in
  ~25 s. Both are above the 70 000 `min_compared` floor. The budget is one constant (`JPEG_PREFIX_BUDGET`) if the
  mutation profile wants a cheaper sweep.
* **The JPEG kill vector is an in-source constant**, not a corpus file, so `corpus_matches_c` and the file-mode
  requests do not see it; only `header_fixed` does. Adding it to `targets/stb_image/corpus/` as well is a one-line
  change if the parent prefers the corpus route (EQUIV_SPOTCHECK section 3 suggests it).
* **G-B widens the table with the most symbols** (DC or AC) rather than forcing a specific slot; G-D forces the
  refinement shape but the band width still follows `spec_start..spec_end` (always 1..63 in that mode). G-C can emit
  succ values in any order, including combinations the C rejects - that is the point, both sides must agree on the
  rejection.
* **Steps 3 and 4 are untouched**: no differential run with the new generators and no mutation re-run here, and no
  score was recomputed. Existing seeds produce different `headers` and `genjpeg` streams from this revision on.

## Commands used

```
cargo test --profile fastcheck -p stb_image-harness -p stb_image-core
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -q -- -D warnings
./target/fastcheck/sbdiff header_fixed --threads 4 --label a6f
./target/fastcheck/sbdiff jpegprefix --threads 4 --label a6f
SB_DUMP_DIR=/tmp/a6f_rust_vecs cargo test --profile fastcheck -p stb_image-harness --test dump_vectors -- --nocapture
python3 evidence/stb_image/proposals/a6c_vectors.py /tmp/a6c_vecs
python3 /tmp/a6f_mutate.py targets/stb_image/core/src/{info.rs,formats.rs,jpeg.rs} <line> <col> <old> <new>
cargo test --profile fastcheck -p stb_image-harness --test diff_smoke header_fixed_vectors_match_c
```
