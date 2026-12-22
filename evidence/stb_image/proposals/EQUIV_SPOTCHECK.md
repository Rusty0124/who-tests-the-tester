# Equivalence spot-check: three E mutants, attacked with crafted differential inputs

Date: 2026-10-15.  Measured tree: <repo root> (MEASUREMENT_LOCK on; base 37da06f, working
commit f129525).  Repo tree was not modified: only this file and the probe scripts listed at the end were added
under evidence/.

Question.  The A6c/A6d triage classified three missed mutants as E (equivalent in this crate: no test can kill
them).  This file is a falsification attempt: for each one, build the input an observation would need, apply the
mutant in a scratch tree, and try to kill it with the project's own differential.

| mutant | triage | verdict here | raw output |
|---|---|---|---|
| core/src/info.rs:30:29 replace << with >> in bmp_set_mask_defaults | E | not killed | section 1 |
| core/src/info.rs:392:17 replace > with == in gif_header_info | E | not killed | section 2 |
| core/src/jpeg.rs:98:21 replace < with == in Huffman::build_fast_ac | E | KILLED | section 3 |
| core/src/info.rs:37:31 replace << with >> (positive control; A6c row 16, classed K) | K | killed, as expected | section 4 |

Method, identical for all four runs.

* All mutation and test work happened in a scratch copy, never in the measured tree:
  rsync -a --exclude evidence --exclude .git --exclude target --exclude build \
      <repo root>/ ~/.cache/equiv-spotcheck/
  After the runs the measured tree's core/src/info.rs and core/src/jpeg.rs are byte-identical to the pristine
  copies kept in the scratch tree (sha256 b1e57a30c959353731582735df67c28d6c9a6ab44ac29ce5fae4fb6b6eddc121 for
  info.rs, d9ca8b3c4594c1d309bd7beb9fede6878a775c9eddc67897fdfdc7acef376bce for jpeg.rs), and git status in the
  measured tree still shows only the pre-existing "M tools/measurement_lock.sh".
* Every mutation was applied by proposals/equiv_spotcheck_mutate.py.  It reads the file from a pristine copy,
  checks that the named 1-based line and column really holds the exact expected token, refuses to treat a shift
  token as a comparison (and vice versa), and only then rewrites that line.  Each run log records the before/after
  line, so the reader can see which token was replaced.
* One mutant is live per run: every run restores all four files from the pristine copies first, then applies
  exactly one mutation.
* Every run rebuilds the crate and only then executes; a build failure is reported as BUILD_FAILED instead of a
  result, so no stale binary is ever scored.
* The differential is the project's own judge: sbh::driver::run_cmd with cmd "corpus" over a corpus of 123 files,
  i.e. the same corpus_requests set (load8/load16/loadf and info/is16/ishdr, req_comp 0..4, flip, unpremul and
  iphone flags, memory + callback modes) and the same compare() that cargo-mutants uses, with FAIL_FAST on.

The corpus (built by proposals/equiv_spotcheck_probe.py, plus 113 real BMP files copied from
build/stb_image/upstream_c/it/output and targets/stb_image/corpus/libjpeg-turbo-testimages):

* jpeg_dht_stale_fast_ac.jpg (677 B, sha256 ab18a64c2cf99afa598f25276d16b3c9db8fb5ed748f772c3c0e13f075e0d112)
* bmp16_c0_h40.bmp (d368fd049f73f789f96f1cc7dd958ddc7fa0ad090cd0758d6523a9013dcbd1f1)
* bmp16_c0_h108_ma0.bmp (845dd259d9a335bf5db064c7886f9530fe02e8fdf15d3b805eac641c48003c77)
* bmp16_c0_h108_maff.bmp (bf816e3c4f0f9f392425f8de7fd9826a112087ae2971b254d006654c9261dc97)
* bmp32_c0_h40.bmp (88258729caefba2e223ec92707a37cb0c6a5ae5ce5bcd7bcd638e6dae3cf0e38)
* bmp32_c0_h124.bmp (76ba29f2d7bc2f970413c6ba69dab2c0524979f04b7e53dd8bb006b9a9ec759e)
* bmp16_c3_h40.bmp (21eb87621f614606213a310d09058cccc96b4ec78af3a744a9cc622a0684e33d)
* gif89a_maxdims.gif, gif87a_maxdims.gif (w = h = 0xFFFF), gif89a_8x8.gif

The pristine baseline below compares 816 cases with 0 divergences.  816 is exactly the 122 BMP/GIF files x 6
compared queries (info/is16/ishdr in memory and callback mode) plus the 84 requests of the one translated (JPEG)
file, so every hand-built input is really compared, and the craft itself does not diverge.

--- raw output, pristine baseline (no mutation), tag baseline_pristine:
=== tag=baseline_pristine which=none date=2026-10-15T13:21:12-04:00
--- scratch tree: ~/.cache/equiv-spotcheck
--- pristine: no mutation applied
RESTORED jpeg98 -> targets/stb_image/core/src/jpeg.rs from ~/.cache/equiv-spotcheck/probe/pristine/jpeg.rs
RESTORED info30 -> targets/stb_image/core/src/info.rs from ~/.cache/equiv-spotcheck/probe/pristine/info.rs
RESTORED info392 -> targets/stb_image/core/src/info.rs from ~/.cache/equiv-spotcheck/probe/pristine/info.rs
RESTORED bmp_ctrl -> targets/stb_image/core/src/info.rs from ~/.cache/equiv-spotcheck/probe/pristine/info.rs
--- mutated/running source lines
info.rs:30               info.mr = 31u32 << 10;
info.rs:392      if w as u32 > crate::MAX_DIMENSIONS {
info.rs:395      if h as u32 > crate::MAX_DIMENSIONS {
jpeg.rs:98               if fast < 255 {
--- cargo test (rebuilds the mutated core, then runs the probe)
   Compiling stb_image-core v0.1.0 (~/.cache/equiv-spotcheck/targets/stb_image/core)
   Compiling stb_image-harness v0.1.0 (~/.cache/equiv-spotcheck/targets/stb_image/harness)
    Finished `fastcheck` profile [optimized + debuginfo] target(s) in 0.48s
     Running tests/equiv_spotcheck.rs (target/fastcheck/deps/equiv_spotcheck-f7da8b5f3387f674)

running 1 test
test crafted_inputs_match_c ... probe dir ~/.cache/equiv-spotcheck/probe/inputs: 123 files
compared=816 divergences=0 rust_panic=0
ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.46s

test_rc=0

## 1. core/src/info.rs:30:29 replace << with >> in bmp_set_mask_defaults

Triage argument (evidence/stb_image/TRIAGE_A6C.md, E arguments and row 11): the line sets info.mr for a 16-bpp,
compress == 0 BMP; BmpData.mr is written only in this function and read only at info.rs:116, which sits in the
compress == 3 branch right after the file's own mask values were loaded at lines 111-113, so the default written
at line 30 is never read.  The C has the same shape (upstream/stb_image.h, stbi__bmp_set_mask_defaults):
if (compress == 0) { if (info->bpp == 16) { info->mr = 31u << 10; info->mg = 31u << 5; info->mb = 31u; } ... }

What an input able to observe the difference would have to look like: it needs a read of BmpData.mr, or of a
value derived from it, after the write.  Checked by grep over core/src: the only reader of .mr/.mg/.mb is the
self-consistency test at info.rs:116, and the only consumer of the struct is bmp_info (info.rs:152-171), which
reads bpp and ma only.  The harness adds no BMP internals either (core/src/testhooks.rs names neither BmpData nor
bmp_).  So an observing input would have to make the crate read mr, and no input can.  What an input CAN do is
reach the write: a 16-bpp BI_RGB BMP takes the call at info.rs:109 (hsz 40/56) or info.rs:134 (hsz 108/124).  The
16-bpp branch never writes ma, and the mutated line does not touch ma, so comp is 3 for both builds either way.

The attempt: six BMPs built so that the write is reached, two of them 16-bpp BI_RGB (hsz 40, and hsz 108 with the
file's own ma both 0 and 0xFF000000), plus bmp32 variants and 113 real BMPs.  Mutation applied with the
token/column check: info.rs line 30 column 29 held "<<", replaced by ">>".  The same log shows line 392 and
jpeg.rs:98 pristine, i.e. this mutation ran alone.

--- raw output, tag m_info30:
=== tag=m_info30 which=info30 date=2026-10-15T13:21:14-04:00
--- scratch tree: ~/.cache/equiv-spotcheck
--- pristine restore, then apply (token + column checked before writing)
RESTORED jpeg98 -> targets/stb_image/core/src/jpeg.rs from ~/.cache/equiv-spotcheck/probe/pristine/jpeg.rs
RESTORED info30 -> targets/stb_image/core/src/info.rs from ~/.cache/equiv-spotcheck/probe/pristine/info.rs
RESTORED info392 -> targets/stb_image/core/src/info.rs from ~/.cache/equiv-spotcheck/probe/pristine/info.rs
RESTORED bmp_ctrl -> targets/stb_image/core/src/info.rs from ~/.cache/equiv-spotcheck/probe/pristine/info.rs
APPLIED info30 -> targets/stb_image/core/src/info.rs line 30 col 29
  before:             info.mr = 31u32 << 10;
  after :             info.mr = 31u32 >> 10;
apply_rc=0
--- mutated/running source lines
info.rs:30               info.mr = 31u32 >> 10;
info.rs:392      if w as u32 > crate::MAX_DIMENSIONS {
info.rs:395      if h as u32 > crate::MAX_DIMENSIONS {
jpeg.rs:98               if fast < 255 {
--- cargo test (rebuilds the mutated core, then runs the probe)
   Compiling stb_image-core v0.1.0 (~/.cache/equiv-spotcheck/targets/stb_image/core)
   Compiling stb_image-harness v0.1.0 (~/.cache/equiv-spotcheck/targets/stb_image/harness)
    Finished `fastcheck` profile [optimized + debuginfo] target(s) in 0.23s
     Running tests/equiv_spotcheck.rs (target/fastcheck/deps/equiv_spotcheck-f7da8b5f3387f674)

running 1 test
test crafted_inputs_match_c ... probe dir ~/.cache/equiv-spotcheck/probe/inputs: 123 files
compared=816 divergences=0 rust_panic=0
ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.46s

test_rc=0

--- verdict 1: NOT KILLED (816 compared, 0 divergences).

The mutant survives every comparison, including the 16-bpp inputs that must reach the write: mr is a dead store,
exactly as the triage argued.  What would flip it: any reader of BmpData.mr - translating the BMP loader would,
or adding a white-box assertion on the struct (see Limits at the end).

For sensitivity, section 4 repeats the experiment with a mutation nine lines below it inside the same function
that IS observable through comp; that control is killed, which shows the probe inputs really do drive
bmp_set_mask_defaults and the differential really is sensitive there.

## 2. core/src/info.rs:392:17 replace > with == in gif_header_info

Triage argument: w and h come from Ctx::get16le, so they are 0..=65535, while MAX_DIMENSIONS is 1 << 24 = 16777216
(core/src/lib.rs:33); both ">" and "==" are therefore false for every reachable value, and the C guard has the
same shape (upstream/stb_image.h:6626-6627, if (g->w > STBI_MAX_DIMENSIONS) return stbi__err("too large", ...),
with g->w = stbi__get16le(s)).

What an input able to observe the difference would have to look like: a GIF whose stored width or height is
16777216 (the mutant then rejects what the C accepts) or larger than 16777216 (the mutant accepts what the C
rejects, decoding an image the C refuses).  The field is 16 bits wide and the only reader is
Ctx::get16le (core/src/ctx.rs:322-325: let z = self.get8() as i32; z + ((self.get8() as i32) << 8)), so w and h
cannot exceed 65535 for any byte string; the guard cannot be reached with a true condition.

The attempt: GIF87a and GIF89a files with w = h = 0xFFFF (the largest value the field can hold - the only input
class where a wrong comparison would show), plus an 8x8 GIF, all run through the info/is16/ishdr differential in
memory and callback mode.  Mutation applied with the token/column check: info.rs line 392 column 17 held ">",
replaced by "=="; line 30 and jpeg.rs:98 are pristine in the same log.

--- raw output, tag m_info392:
=== tag=m_info392 which=info392 date=2026-10-15T13:21:16-04:00
--- scratch tree: ~/.cache/equiv-spotcheck
--- pristine restore, then apply (token + column checked before writing)
RESTORED jpeg98 -> targets/stb_image/core/src/jpeg.rs from ~/.cache/equiv-spotcheck/probe/pristine/jpeg.rs
RESTORED info30 -> targets/stb_image/core/src/info.rs from ~/.cache/equiv-spotcheck/probe/pristine/info.rs
RESTORED info392 -> targets/stb_image/core/src/info.rs from ~/.cache/equiv-spotcheck/probe/pristine/info.rs
RESTORED bmp_ctrl -> targets/stb_image/core/src/info.rs from ~/.cache/equiv-spotcheck/probe/pristine/info.rs
APPLIED info392 -> targets/stb_image/core/src/info.rs line 392 col 17
  before:     if w as u32 > crate::MAX_DIMENSIONS {
  after :     if w as u32 == crate::MAX_DIMENSIONS {
apply_rc=0
--- mutated/running source lines
info.rs:30               info.mr = 31u32 << 10;
info.rs:392      if w as u32 == crate::MAX_DIMENSIONS {
info.rs:395      if h as u32 > crate::MAX_DIMENSIONS {
jpeg.rs:98               if fast < 255 {
--- cargo test (rebuilds the mutated core, then runs the probe)
   Compiling stb_image-core v0.1.0 (~/.cache/equiv-spotcheck/targets/stb_image/core)
   Compiling stb_image-harness v0.1.0 (~/.cache/equiv-spotcheck/targets/stb_image/harness)
    Finished `fastcheck` profile [optimized + debuginfo] target(s) in 0.24s
     Running tests/equiv_spotcheck.rs (target/fastcheck/deps/equiv_spotcheck-f7da8b5f3387f674)

running 1 test
test crafted_inputs_match_c ... probe dir ~/.cache/equiv-spotcheck/probe/inputs: 123 files
compared=816 divergences=0 rust_panic=0
ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.44s

test_rc=0

--- verdict 2: NOT KILLED (816 compared, 0 divergences).

This one is not merely unobserved, it is unobservable through any test: no Ctx content can make get16le return
1 << 24, so the mutated guard is false-unreachable for every input (the sibling 395:17 for h is identical).  The E
label is correct with no caveat.

## 3. core/src/jpeg.rs:98:21 replace < with == in Huffman::build_fast_ac

Triage argument (evidence/stb_image/TRIAGE_A6D_JPEG.md, group "build_fast_ac / fast_ac bookkeeping"): with the
mutated comparison the body runs only for entries with fast == 255, and producing a non-zero fast_ac entry needs
size[255] + (values[255] & 15) <= 9, while values[255] is written only by a DHT declaring n == 256 symbols, and
in any such table symbol 255 has a code of at least 9 bits, so no entry is ever produced and the table stays
zero.

Why that argument is incomplete: it assumes the table is built once.  Both the C and the Rust keep the table in
the per-image huff_ac[4] / huff_dc[4] and rebuild it in place for every DHT segment with the same table id.
stbi__build_huffman (upstream/stb_image.h:2003-2046) and Huffman::build (core/src/jpeg.rs:44-91) reset only
size[0..k] (plus size[k] = 0) and the DHT loop writes values[0..n-1] only.  So a second DHT for the same slot
leaves values[255] and (if it declares fewer than 255 symbols) size[255] at their earlier values.  The
"256 symbols imply a code of at least 9 bits" step also only holds for the last symbol when the count bytes allow
it at all: count[] is a byte array, so n == 256 has to be split (255 codes of length 8 plus 1 of length 9).

What an input able to observe the difference would have to look like: a JPEG that (a) first builds AC table 0
with n == 256 symbols, so values[255] is written (set its RS byte to 0x01: run 0, magbits 1); (b) then rebuilds
AC table 0 with n == 255 symbols of length 8, which leaves fast[510] and fast[511] at the 0xff not-accelerated
sentinel (255 length-8 codes cover only indexes 0..509) and resets size[255] to 0; (c) has entropy data whose
first AC index is one of those holes.  Then the mutant computes fast_ac[510] = (1 * 256) + (0 * 16) + (0 + 1) =
257 and takes the fast path, consuming 1 bit, while the C and the unmutated Rust see the sentinel, take the slow
path, find no code in the incomplete table and return "bad huffman code".

The attempt: jpeg_dht_stale_fast_ac.jpg (677 B).  Structure, verified with proposals/jpeg_parse.py:

  marker db at 0x2    len 67   payload 65
  marker c4 at 0x47   len 20   payload 18  table=00 counts=[1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0] n=1  values[0]=00
  marker c4 at 0x5d   len 275  payload 273 table=10 counts=[0,0,0,0,0,0,0,255,1,0,0,0,0,0,0,0] n=256 values[n-1]=01
  marker c4 at 0x172  len 274  payload 272 table=10 counts=[0,0,0,0,0,0,0,255,0,0,0,0,0,0,0,0] n=255 values[n-1]=00
  marker c0 at 0x286  len 11   payload 9
  marker da at 0x293  len 8    payload 6
  entropy data starts at 0x29d: 7f8000000000ffd9

The entropy bytes 7f 80 are the bit string 0 (DC code of the DC table 0, one code of length 1) then 111111110,
i.e. an AC index of 510 - exactly a hole of the rebuilt table.  Mutation applied with the token/column check:
jpeg.rs line 98 column 21 held "<", replaced by "=="; info.rs lines 30/392 are pristine in the same log, so this
mutation ran alone.

--- raw output, tag m_jpeg98:
=== tag=m_jpeg98 which=jpeg98 date=2026-10-15T13:21:17-04:00
--- scratch tree: ~/.cache/equiv-spotcheck
--- pristine restore, then apply (token + column checked before writing)
RESTORED jpeg98 -> targets/stb_image/core/src/jpeg.rs from ~/.cache/equiv-spotcheck/probe/pristine/jpeg.rs
RESTORED info30 -> targets/stb_image/core/src/info.rs from ~/.cache/equiv-spotcheck/probe/pristine/info.rs
RESTORED info392 -> targets/stb_image/core/src/info.rs from ~/.cache/equiv-spotcheck/probe/pristine/info.rs
RESTORED bmp_ctrl -> targets/stb_image/core/src/info.rs from ~/.cache/equiv-spotcheck/probe/pristine/info.rs
APPLIED jpeg98 -> targets/stb_image/core/src/jpeg.rs line 98 col 21
  before:             if fast < 255 {
  after :             if fast == 255 {
apply_rc=0
--- mutated/running source lines
info.rs:30               info.mr = 31u32 << 10;
info.rs:392      if w as u32 > crate::MAX_DIMENSIONS {
info.rs:395      if h as u32 > crate::MAX_DIMENSIONS {
jpeg.rs:98               if fast == 255 {
--- cargo test (rebuilds the mutated core, then runs the probe)
   Compiling stb_image-core v0.1.0 (~/.cache/equiv-spotcheck/targets/stb_image/core)
   Compiling stb_image-harness v0.1.0 (~/.cache/equiv-spotcheck/targets/stb_image/harness)
    Finished `fastcheck` profile [optimized + debuginfo] target(s) in 0.48s
     Running tests/equiv_spotcheck.rs (target/fastcheck/deps/equiv_spotcheck-f7da8b5f3387f674)

running 1 test
test crafted_inputs_match_c ... probe dir ~/.cache/equiv-spotcheck/probe/inputs: 123 files
compared=73 divergences=1 rust_panic=0
DIVERGENCE: jpeg | op=load8 req_comp=0 flip=false unprem=false iphone=false mode=mem sched=[] aux=0 aux2=0 len=677 | file=div_jpeg_21522f17107d2842_1.bin | null_result c=true rust=false; x c=-12345 rust=8; y c=-12345 rust=8; comp c=-12345 rust=1; failure_reason c=Some("bad huffman code") rust=Some("bad png sig"); pixels len c=0 rust=64 first_diff=None hash c=cbf29ce484222325 rust=f906f6dd67750825

thread 'crafted_inputs_match_c' (3516657) panicked at targets/stb_image/harness/tests/equiv_spotcheck.rs:55:5:
assertion `left == right` failed: divergences: ["jpeg | op=load8 req_comp=0 flip=false unprem=false iphone=false mode=mem sched=[] aux=0 aux2=0 len=677 | file=div_jpeg_21522f17107d2842_1.bin | null_result c=true rust=false; x c=-12345 rust=8; y c=-12345 rust=8; comp c=-12345 rust=1; failure_reason c=Some(\"bad huffman code\") rust=Some(\"bad png sig\"); pixels len c=0 rust=64 first_diff=None hash c=cbf29ce484222325 rust=f906f6dd67750825"]
  left: 1
 right: 0
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
FAILED

failures:

failures:
    crafted_inputs_match_c

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.13s

error: test failed, to rerun pass `-p stb_image-harness --test equiv_spotcheck`
test_rc=101

--- verdict 3: KILLED.

The unmutated baseline agrees with the C on all 84 requests of this file (0 divergences).  With the mutant alone
live, the very first request that decodes (load8, req_comp 0, memory mode) diverges: the C returns NULL with
"bad huffman code", the mutated Rust returns an 8x8 x 1 image with 64 pixel bytes because its bogus fast_ac[510]
entry sends the decoder down the fast path.  The Rust-side reason string reads "bad png sig" only because the
successful decode never overwrote the failure reason left by the PNG probe; the fields that carry the kill are
null_result, ret, x, y, comp and the pixel buffer.

So jpeg.rs:98:21 is NOT equivalent, and the A6d E row for it is wrong.  A single 677-byte file added to
targets/stb_image/corpus/ (or the equivalent input added to the smoke corpus) flips cargo-mutants' verdict for it
to caught, since corpus_matches_c walks the corpus and corpus_requests includes load8 in memory mode.

## 4. Positive control: core/src/info.rs:37:31 replace << with >> (A6c row 16, classed K)

To show the BMP inputs really drive bmp_set_mask_defaults and that my comparison really is sensitive to a
behavioural change inside that function (rather than "the inputs never got there"), the same probe was run with
the observable mutation nine lines below the first one: the 32-bpp alpha default info.ma = 0xffu32 << 24 becomes
0xffu32 >> 24 = 0, which makes bmp_info report comp = 3 where the C reports 4.

--- raw output, tag m_bmp_ctrl:
=== tag=m_bmp_ctrl which=bmp_ctrl date=2026-10-15T13:21:18-04:00
--- scratch tree: ~/.cache/equiv-spotcheck
--- pristine restore, then apply (token + column checked before writing)
RESTORED jpeg98 -> targets/stb_image/core/src/jpeg.rs from ~/.cache/equiv-spotcheck/probe/pristine/jpeg.rs
RESTORED info30 -> targets/stb_image/core/src/info.rs from ~/.cache/equiv-spotcheck/probe/pristine/info.rs
RESTORED info392 -> targets/stb_image/core/src/info.rs from ~/.cache/equiv-spotcheck/probe/pristine/info.rs
RESTORED bmp_ctrl -> targets/stb_image/core/src/info.rs from ~/.cache/equiv-spotcheck/probe/pristine/info.rs
APPLIED bmp_ctrl -> targets/stb_image/core/src/info.rs line 37 col 31
  before:             info.ma = 0xffu32 << 24;
  after :             info.ma = 0xffu32 >> 24;
apply_rc=0
--- mutated/running source lines
info.rs:30               info.mr = 31u32 << 10;
info.rs:392      if w as u32 > crate::MAX_DIMENSIONS {
info.rs:395      if h as u32 > crate::MAX_DIMENSIONS {
jpeg.rs:98               if fast < 255 {
--- cargo test (rebuilds the mutated core, then runs the probe)
   Compiling stb_image-core v0.1.0 (~/.cache/equiv-spotcheck/targets/stb_image/core)
   Compiling stb_image-harness v0.1.0 (~/.cache/equiv-spotcheck/targets/stb_image/harness)
    Finished `fastcheck` profile [optimized + debuginfo] target(s) in 0.48s
     Running tests/equiv_spotcheck.rs (target/fastcheck/deps/equiv_spotcheck-f7da8b5f3387f674)

running 1 test
test crafted_inputs_match_c ... probe dir ~/.cache/equiv-spotcheck/probe/inputs: 123 files
compared=25 divergences=1 rust_panic=0
DIVERGENCE: bmp | op=info req_comp=0 flip=false unprem=false iphone=false mode=mem sched=[] aux=0 aux2=0 len=202 | file=div_bmp_1beca25ab7abc1e8_1.bin | comp c=4 rust=3

thread 'crafted_inputs_match_c' (3516918) panicked at targets/stb_image/harness/tests/equiv_spotcheck.rs:55:5:
assertion `left == right` failed: divergences: ["bmp | op=info req_comp=0 flip=false unprem=false iphone=false mode=mem sched=[] aux=0 aux2=0 len=202 | file=div_bmp_1beca25ab7abc1e8_1.bin | comp c=4 rust=3"]
  left: 1
 right: 0
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
FAILED

failures:

failures:
    crafted_inputs_match_c

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s

error: test failed, to rerun pass `-p stb_image-harness --test equiv_spotcheck`
test_rc=101

--- control result: KILLED (25 compared, 1 divergence: bmp | op=info | comp c=4 rust=3, on
bmp32_c0_h124.bmp, the 32-bpp V4 file, 202 bytes).

That is the expected divergence for this mutation, which confirms (a) the crafted BMP headers are parsed far
enough to reach the bmp_set_mask_defaults call sites and the mask/alpha defaults, and (b) the differential used
here detects an observable change in that function.  Mutation 30:29 therefore survives section 1's test because
mr is unread, not because the input missed the line.

## Limits and caveats

* Mutant 1 (info.rs:30:29) is E for the differential and, more precisely, E-because-dead: the only thing that
  changed is a field no code path reads.  A white-box #[cfg(test)] test inside core that calls bmp_parse_header
  and asserts BmpData.mr == 31 << 10 would fail under this mutant, but it would be asserting an unread dead
  store rather than behaviour, no such test exists in the suite, and the differential harness cannot reach the
  field at all.  The E call stands for the suite as it is judged; the mutant turns K as soon as the BMP loader is
  translated (as TRIAGE_A6C.md already notes).
* Mutant 2 (info.rs:392:17, and 395:17 with it) is unobservable for any test: get16le's range is 0..=65535.
* Mutant 3 (jpeg.rs:98:21) is killed by one crafted input; the kill vector is deterministic and 677 bytes long,
  so it is cheap to add to the corpus.
* Nothing here changes the A6d measurement: no mutant was applied in the measured tree, no file under targets/
  was touched there, and the tree's core/src/info.rs and core/src/jpeg.rs hash-match the pristine copies used in
  the scratch tree.

## Artifacts committed with this file

* proposals/equiv_spotcheck_probe.py - builds the ten hand-crafted inputs (JPEG, BMPs, GIFs) and prints the path
  and length of each.
* proposals/equiv_spotcheck_mutate.py - apply / restore / show for the four mutations, each guarded by a
  line-and-column token check.
* proposals/equiv_spotcheck.rs - the probe test (identical copy of the scratch tree's
  targets/stb_image/harness/tests/equiv_spotcheck.rs); it runs run_cmd("corpus") over every file in SB_PROBE_DIR
  and fails on any divergence, printing the divergence samples.
* proposals/run_mutants.sh - the driver: pristine restore, apply one mutation, rebuild, run, one raw log per tag;
  it reports BUILD_FAILED instead of a result if the mutated crate does not compile.
* proposals/jpeg_parse.py - the JPEG marker dumper used to verify the crafted vector's structure.
