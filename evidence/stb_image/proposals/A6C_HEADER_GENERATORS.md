# Proposal: header generator changes to kill the 53 class-K A6c survivors

Status: **proposal only.** Written 2026-10-14 under `MEASUREMENT_LOCK` (harness frozen). Nothing here has been applied,
and no mutant has been run against it. Triage: `../TRIAGE_A6C.md`.

Verified so far: the C result of all 45 fixed vectors (`a6c_vectors_c_oracle.txt`, upstream `stb_image.h`
`2c980bb`, `-O2 -fwrapv -DSTBI_NO_SIMD`), and the **unmutated** Rust core equal to the C on all 45
(`a6c_vectors_rust_unmutated.txt`, memory mode). Not verified: that each mutant actually dies. That needs the lock off and
a new pre-registered run (BENCHMARK.md amendment **first**). The score must not be touched before that.

Two parts. **Part A** (fixed vectors) is deterministic and on its own covers every K row in the triage table. **Part B**
(generator branches) widens the random search around the same classes, so neighbouring operator swaps get caught too.

## Part A — fixed-vector differential (new test in `harness/tests/diff_smoke.rs`)

Port `a6c_vectors.py` to a Rust fn `internal::header_fixed_vectors() -> Vec<(&'static str, Vec<u8>)>` (same builders:
`bmp`, `tga`, `pic`, HDR strings). Then run every vector through `{OP_INFO, OP_IS16, OP_ISHDR} × {MODE_MEM, MODE_CB}`.
Use `MODE_CB` with an **empty** schedule (full 128-byte refills, the configuration in which `a6c_vectors_c_oracle.txt`
shows `cb_consumed` 256 for B13 vs 128 for B13b), plus schedules `[1]` and `[7]`:

```rust
// driver.rs
fn header_fixed(j: &Job, t: usize, r: &mut Runner) {
    if t != 0 { return; }
    for (_name, data) in internal::header_fixed_vectors() {
        for op in [OP_INFO, OP_IS16, OP_ISHDR] {
            for (mode, sched) in [(MODE_MEM, vec![]), (MODE_CB, vec![]), (MODE_CB, vec![1u16]), (MODE_CB, vec![7])] {
                let mut rq = Request::new(op, data.clone());
                rq.mode = mode;
                rq.sched = sched;
                r.check(&rq);
            }
        }
    }
}
// diff_smoke.rs
#[test]
fn header_fixed_vectors_match_c() {
    check("header_fixed", 45 * 3 * 4);
}
```

Cost: 540 requests, well under a second. It needs no new oracle; the existing worker already returns
family/x/y/comp/ret/reason/src_pos.

Which vectors kill which mutants (predicted; see the triage table for the reasoning):

| vector(s) | C outcome (executed) | mutants |
|---|---|---|
| B01 V3 32bpp BI_RGB | ret 1, comp 4 | info 25:5×2, 25:17, 28:17, 29:21, 33:28, 37:31, 84:12, 107:31, 107:43, 108:29, 163:43, 163:37 |
| B02 offset 0 / B16 offset −1 | ret 1 / ret 0 | 67:20×2, 100:29 |
| B03 RLE 24bpp | ret 0 | 86:26 |
| B04 BITFIELDS 24bpp | ret 0 | 92:38, 92:56 |
| B05/B06 equal masks | ret 0 | 107:25, 107:43, 116:32, 116:54 |
| B07 565 masks | ret 1 | 110:36 |
| B08 r==g≠b / B09 r≠g==b | ret 1 | 116:43, 116:54, 116:32 |
| B10 V4 / B11 V5 | ret 1 | 125:27, 125:20, 125:34 |
| B12 V4 32bpp BI_RGB file ma=0 | comp 4 | 132:25, 25:17, 28:17 |
| B13 / B13b, MODE_CB only | cb src_pos 256 / 128 | 140:20 |
| B14 V4 24bpp compress=0xFFFFFFFF ma=0xff000000 | comp 3 (B14b: 4) | 163:54 |
| B15 OS/2 hsz 12 | ret 1 | 84:12 |
| B18 V3 16bpp BI_RGB | comp 3 | 33:28 |
| T01/T02/T03 dimension 1 | fam 8, ret 1 | formats 172:22, 175:22; info 226:14, 231:14 |
| T04/T05/T06/T07 colormapped | ret 1/1/0/1 | 238:36, 238:31, 238:58 |
| P01/P02/P03 | fam 4, comp 4/3/4 | formats 91:5, 95:5, 105:5; info 355:18, 364:20, 368:44, 368:37×2 |
| P04/P04b `y == (1<<28)/x` | ret 1 | 339:32 |
| P05 10+1 packets (P06 9+1 control) | ret 0 (P06: 1) | 350:21 |
| H01_line1023 | ret 1 | 429:33 (hang → timeout), 429:19, 429:47 |
| H02 1023 + FORMAT suffix | ret 0 | 429:19 |
| H03/H04/H05 isspace before number | ret 1 | 444:13, 445:11×2 (445 `-=` panics under fastcheck overflow checks) |

## Part B — structured branches for `internal::header_input`

Today 7 of the 8 branches append random bytes after the magic. Proposal: keep those branches unchanged (they
cover truncation/garbage) and add structured siblings. Raise `rng.below(8)` to `rng.below(12)` and route 8..=11 to the
builders below. Existing seeds will then produce different streams, so record this in the amendment. Byte flips and
truncations (the tail loop) still apply on top.

```rust
// BMP: planes == 1 always; hsz/bpp/compression/masks drawn from the boundary sets
8 => {
    let hsz = *rng.pick(&[12u32, 40, 56, 108, 124]);
    let bpp = *rng.pick(&[1u16, 4, 8, 16, 24, 32, 0, 15]);
    let comp = *rng.pick(&[0u32, 0, 1, 2, 3, 3, 4, 5, 0xFFFF_FFFF, 0x8000_0000]);
    let offset = *rng.pick(&[54u32, 0, 0xFFFF_FFFF, 0x7FFF_FFFF, 138]);
    let m = rng.below(5); // mask shape
    let pick_mask = |rng: &mut Rng| *rng.pick(&[0u32, 0xF800, 0x07E0, 0x001F, 0x7C00, 0x00FF_0000, 0xFF00_0000, 0xFF]);
    let (mut mr, mut mg, mut mb) = (pick_mask(rng), pick_mask(rng), pick_mask(rng));
    match m { 0 => { mg = mr; mb = mr; } 1 => mg = mr, 2 => mb = mg, _ => {} }
    let ma = *rng.pick(&[0u32, 0xFF00_0000, 0x00FF_0000, 1]);
    v = bmp_header(hsz, rng.below(70000) as u32, rng.below(70000) as u32, bpp, comp, offset, [mr, mg, mb, ma]);
    let pad = *rng.pick(&[0usize, 8, 64, 200]); // >128 total makes V4/V5 tail consumption visible in MODE_CB
    v.extend((0..pad).map(|_| rng.byte()));
}
// TGA: dimensions from {0,1,2,random}; colormapped half the time with a VALID palette entry size
9 => {
    let cm = rng.chance(1, 2) as u8;
    let it = if cm == 1 { *rng.pick(&[1u8, 9, 2]) } else { *rng.pick(&[2u8, 3, 10, 11, 1]) };
    let dim = |rng: &mut Rng| *rng.pick(&[0u16, 1, 1, 2, rng.below(65536) as u16]);
    let pal = *rng.pick(&[8u8, 15, 16, 24, 32, 0, 7]);
    let bpp = *rng.pick(&[8u8, 16, 15, 24, 32, 0, 12]);
    v = tga_header(cm, it, pal, dim(rng), dim(rng), bpp);
    v.extend((0..rng.below(40)).map(|_| rng.byte()));
}
// PIC: "PICT" tag (most of the time), dims around the (1<<28)/x boundary, a 1..=12 packet chain with size 8
10 => {
    let x = *rng.pick(&[0u16, 1, 8, 4097, 65535, rng.below(65536) as u16]);
    let y = if x != 0 && rng.chance(1, 2) { ((1u32 << 28) / x as u32 + rng.below(3) as u32 - 1).min(65535) as u16 } else { rng.below(65536) as u16 };
    v = pic_header(rng.chance(3, 4), x, y);
    let n = 1 + rng.below(12) as usize;
    for k in 0..n {
        let chained = (k + 1 < n) as u8;
        let size = if rng.chance(9, 10) { 8 } else { rng.byte() };
        let channel = *rng.pick(&[0x10u8, 0x80, 0x40, 0x20, 0xE0, 0xF0, 0]);
        v.extend_from_slice(&[chained, size, 0, channel]);
    }
    v.extend((0..rng.below(3) * 8).map(|_| 0)); // 0 trailing bytes exercises the at_eof failure
}
// HDR: header line lengths around the 1023-byte token limit, isspace variants before the numbers
_ => {
    v.extend_from_slice(b"#?RADIANCE\n");
    if rng.chance(1, 2) {
        let n = 1020 + rng.below(7) as usize;              // 1020..=1026
        v.extend(std::iter::repeat(b'x').take(n));
        if rng.chance(1, 3) { v.extend_from_slice(b"FORMAT=32-bit_rle_rgbe"); } // overflow remainder
        v.push(b'\n');
    }
    if rng.chance(4, 5) { v.extend_from_slice(b"FORMAT=32-bit_rle_rgbe\n"); }
    v.push(b'\n');
    let ws = |rng: &mut Rng| -> &'static [u8] { *rng.pick(&[&b" "[..], b"  ", b" \t", b" \x0b\x0c\r", b" +", b" -"]) };
    v.extend_from_slice(b"-Y"); v.extend_from_slice(ws(rng)); v.extend_from_slice(rng.below(70000).to_string().as_bytes());
    v.extend_from_slice(b" +X"); v.extend_from_slice(ws(rng)); v.extend_from_slice(rng.below(70000).to_string().as_bytes());
    v.push(b'\n');
}
```

`bmp_header`, `tga_header` and `pic_header` are direct ports of `bmp()`, `tga()` and `pic()` in `a6c_vectors.py`
(little-endian BMP/TGA fields, big-endian PIC dims, PIC tag at offset 88, packets at offset 104).

Expected hit rates per 15 000-request `headers` run, if the 4 new branches take 4/12 of requests (≈1 250 each).
Passing BMP planes check: 100 % (was ≈1e-5). PIC with tag: 75 %. TGA dim==1: ≈ 40 % of the dims drawn. HDR 1023-byte
line: ≈ 1/14 of HDR-structured cases ≈ 90 per run. These are estimates from the pick tables, not measured.

## What the operator has to do (in this order)

1. Write and commit a BENCHMARK.md amendment for the new generator/test **before** any run: it changes the
   `headers` stream and adds a test, so earlier A6-family scores stay as published.
2. `tools/measurement_lock.sh off`, apply Part A (and Part B if wanted), run `make verify-quick`. The fixed vectors
   must match the C with no divergence. The unmutated core already matches on all 45 in memory mode; callback mode
   has not been checked yet.
3. Re-run cargo-mutants on the 53 K mutants with `--re`, and on the 11 E mutants as a control (they should still be
   missed; if one is killed, its E argument is wrong).
