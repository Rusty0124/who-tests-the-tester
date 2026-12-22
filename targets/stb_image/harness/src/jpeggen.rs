//! JPEG generator (baseline / extended / progressive, all sampling layouts, restart intervals, Adobe/JFIF variants)
//! and structure-aware mutators (segment surgery, header boundary values, entropy-data damage).
//!
//! The generator builds quantised coefficient blocks (from smooth synthetic images or random extreme values),
//! turns every scan into a stream of abstract tokens (Huffman symbol / raw bits / restart), derives optimal Huffman
//! tables from the symbols that were actually emitted and serialises everything. No external encoder is involved.

use crate::rng::Rng;

pub const SOI: [u8; 2] = [0xff, 0xd8];

#[derive(Clone, Debug)]
pub struct CompSpec {
    pub id: u8,
    pub h: usize,
    pub v: usize,
    pub tq: usize,
    /// DC / AC Huffman table ids (0..3)
    pub td: usize,
    pub ta: usize,
}

#[derive(Clone, Debug)]
pub struct JpegSpec {
    pub w: usize,
    pub h: usize,
    pub comps: Vec<CompSpec>,
    pub progressive: bool,
    pub sof_marker: u8,
    pub restart: usize,
    pub jfif: bool,
    pub adobe: Option<u8>,
    pub quant16: bool,
    pub random_coefs: u8, // 0 = from image, 1 = small random, 2 = extreme random
    pub interleave_baseline: bool,
    pub flat_tables: bool,
    pub extra_segments: bool,
    /// A6f G-B: one DHT declares `n == 256` symbols (the last symbol slot is written)
    pub full_dht: bool,
    /// A6f G-C: draw progressive `succ_high` / `succ_low` from the 13 boundary set
    pub succ_extreme: bool,
    /// A6f G-D: dense AC coefficients plus a refinement scan that walks the band in the `eob_run` path
    pub ref_drain: bool,
    /// A6f G-E: minimum-length (2) COM / APPn segments
    pub short_segments: bool,
    pub quant: [[u16; 64]; 4],
}

fn cat(v: i32) -> u32 {
    32 - v.unsigned_abs().leading_zeros()
}

#[derive(Clone, Copy, Debug)]
enum Tok {
    /// (class*4 + id, symbol)
    Sym(u8, u8),
    Bits(u32, u8),
    Rst,
}

pub struct Layout {
    hmax: usize,
    vmax: usize,
    mcux: usize,
    mcuy: usize,
}

impl JpegSpec {
    fn layout(&self) -> Layout {
        let hmax = self.comps.iter().map(|c| c.h).max().unwrap_or(1);
        let vmax = self.comps.iter().map(|c| c.v).max().unwrap_or(1);
        Layout {
            hmax,
            vmax,
            mcux: self.w.div_ceil(8 * hmax),
            mcuy: self.h.div_ceil(8 * vmax),
        }
    }
    /// effective (non-padded) block dimensions of component `c`
    fn eff_blocks(&self, l: &Layout, c: &CompSpec) -> (usize, usize) {
        let x = (self.w * c.h).div_ceil(l.hmax);
        let y = (self.h * c.v).div_ceil(l.vmax);
        (x.div_ceil(8), y.div_ceil(8))
    }
}

/// zigzag order: index = position in the zigzag scan, value = row-major position
const ZZ: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

fn below_small(rng: &mut Rng) -> usize {
    let n = if rng.chance(1, 3) { 4 } else { 2 };
    rng.below(n) as usize
}

pub fn random_spec(rng: &mut Rng, max_dim: usize) -> JpegSpec {
    let ncomp = match rng.below(20) {
        0..=7 => 1,
        8..=16 => 3,
        _ => 4,
    };
    let ref_drain = rng.chance(1, 10);
    let (mut w, mut h) = match rng.below(20) {
        0 => (1, 1 + rng.below(40) as usize),
        1 => (1 + rng.below(40) as usize, 1),
        2 => (8, 8),
        3 => (
            *rng.pick(&[7usize, 9, 15, 16, 17, 31, 33]),
            *rng.pick(&[7usize, 9, 15, 16, 17, 31, 33]),
        ),
        _ => (
            1 + rng.below(max_dim as u64) as usize,
            1 + rng.below(max_dim as u64) as usize,
        ),
    };
    let sampling: &[(usize, usize)] = &[
        (1, 1),
        (2, 1),
        (1, 2),
        (2, 2),
        (4, 1),
        (1, 4),
        (4, 2),
        (2, 4),
        (4, 4),
        (3, 1),
        (3, 3),
        (3, 2),
    ];
    let mut comps = vec![];
    let (bh, bv) = if ncomp == 1 {
        (1, 1)
    } else {
        *rng.pick(sampling)
    };
    let ids: Vec<u8> = match (ncomp, rng.below(6)) {
        (3, 0) => vec![b'R', b'G', b'B'],
        (3, 1) => vec![0, 1, 2],
        (3, _) => vec![1, 2, 3],
        (4, 0) => vec![b'C', b'M', b'Y', b'K'],
        (4, _) => vec![1, 2, 3, 4],
        (_, 0) => vec![0],
        (_, _) => vec![1],
    };
    for (i, id) in ids.iter().enumerate().take(ncomp) {
        // component 0 carries the large sampling factors; the others are divisors (valid layout)
        let (h, v) = if i == 0 {
            (bh, bv)
        } else {
            let hs: Vec<usize> = (1..=bh).filter(|d| bh % d == 0).collect();
            let vs: Vec<usize> = (1..=bv).filter(|d| bv % d == 0).collect();
            if rng.chance(1, 3) {
                (bh, bv)
            } else {
                (*rng.pick(&hs), *rng.pick(&vs))
            }
        };
        comps.push(CompSpec {
            id: *id,
            h,
            v,
            tq: below_small(rng),
            td: below_small(rng),
            ta: below_small(rng),
        });
    }
    if ref_drain {
        // G-D: two or more blocks per component, so a refinement scan can enter the `eob_run` path
        w = 16 * (1 + rng.below(2) as usize);
        h = 8 * (1 + rng.below(2) as usize);
    }
    let progressive = rng.chance(2, 5) || ref_drain;
    let mut quant = [[1u16; 64]; 4];
    for q in quant.iter_mut() {
        let base = *rng.pick(&[1u16, 2, 4, 8, 16, 32, 64, 128, 255]);
        for (i, e) in q.iter_mut().enumerate() {
            *e = match rng.below(40) {
                0 => 0,
                1 => 65535,
                2 => 256 + rng.below(1000) as u16,
                _ => (base as u32 + (i as u32 * rng.below(4) as u32)).min(255) as u16,
            };
        }
    }
    let quant16 = quant.iter().flatten().any(|&v| v > 255) || rng.chance(1, 10);
    JpegSpec {
        w,
        h,
        comps,
        progressive,
        sof_marker: if progressive {
            0xc2
        } else if rng.chance(1, 4) {
            0xc1
        } else {
            0xc0
        },
        restart: if ref_drain {
            0
        } else if rng.chance(1, 3) {
            1 + rng.below(12) as usize
        } else {
            0
        },
        jfif: rng.chance(1, 2),
        adobe: if rng.chance(1, 3) {
            Some(*rng.pick(&[0u8, 1, 2, 2, 0, 3]))
        } else {
            None
        },
        quant16,
        random_coefs: if ref_drain {
            3
        } else {
            match rng.below(10) {
                0..=6 => 0,
                7..=8 => 1,
                _ => 2,
            }
        },
        interleave_baseline: rng.chance(3, 4),
        flat_tables: rng.chance(1, 5),
        extra_segments: rng.chance(1, 4),
        full_dht: rng.chance(1, 6),
        succ_extreme: rng.chance(1, 8),
        ref_drain,
        short_segments: rng.chance(1, 6),
        quant,
    }
}

type Block = [i32; 64]; // zigzag order

struct Planes {
    /// per component: blocks (padded to MCU multiples), row-major
    blocks: Vec<Vec<Block>>,
    bw: Vec<usize>,
}

fn smooth_plane(rng: &mut Rng, w: usize, h: usize) -> Vec<u8> {
    let (ax, ay, c) = (rng.range(-6, 6), rng.range(-6, 6), rng.range(0, 255));
    let noise = *rng.pick(&[0u32, 2, 10, 60, 255]);
    let mut p = Vec::with_capacity(w * h);
    let (rx, ry, rw, rh) = (
        rng.below(w as u64 + 1) as usize,
        rng.below(h as u64 + 1) as usize,
        1 + rng.below(20) as usize,
        1 + rng.below(20) as usize,
    );
    for y in 0..h {
        for x in 0..w {
            let mut v = c + ax * x as i64 + ay * y as i64;
            if x >= rx && x < rx + rw && y >= ry && y < ry + rh {
                v = 255 - v;
            }
            if noise > 0 {
                v += rng.below(noise as u64) as i64 - (noise / 2) as i64;
            }
            p.push(v.clamp(0, 255) as u8);
        }
    }
    p
}

fn cos_table() -> &'static [[f32; 8]; 8] {
    static T: std::sync::OnceLock<[[f32; 8]; 8]> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let mut t = [[0f32; 8]; 8];
        for (x, row) in t.iter_mut().enumerate() {
            for (u, e) in row.iter_mut().enumerate() {
                *e = (((2 * x + 1) as f32 * u as f32 * std::f32::consts::PI) / 16.0).cos();
            }
        }
        t
    })
}

/// floating point forward DCT of one 8x8 block, quantised; output in zigzag order
fn fdct_quant(px: &[f32; 64], q: &[u16; 64]) -> Block {
    let ct = cos_table();
    // separable: rows first
    let mut tmp = [0f32; 64]; // tmp[y*8+u]
    for y in 0..8 {
        for u in 0..8 {
            let mut s = 0f32;
            for x in 0..8 {
                s += px[y * 8 + x] * ct[x][u];
            }
            tmp[y * 8 + u] = s;
        }
    }
    let mut out = [0i32; 64];
    for (zi, o) in out.iter_mut().enumerate() {
        let rm = ZZ[zi];
        let (v, u) = (rm / 8, rm % 8);
        let mut s = 0f32;
        for y in 0..8 {
            s += tmp[y * 8 + u] * ct[y][v];
        }
        let cu = if u == 0 {
            std::f32::consts::FRAC_1_SQRT_2
        } else {
            1.0
        };
        let cv = if v == 0 {
            std::f32::consts::FRAC_1_SQRT_2
        } else {
            1.0
        };
        let d = s * cu * cv / 4.0;
        *o = (d / (q[rm].max(1)) as f32).round() as i32;
    }
    out
}

fn make_planes(rng: &mut Rng, spec: &JpegSpec, l: &Layout) -> Planes {
    let mut blocks = vec![];
    let mut bws = vec![];
    for c in &spec.comps {
        let bw = l.mcux * c.h;
        let bh = l.mcuy * c.v;
        bws.push(bw);
        let (cx, cy) = (
            (spec.w * c.h).div_ceil(l.hmax),
            (spec.h * c.v).div_ceil(l.vmax),
        );
        let plane = smooth_plane(rng, cx.max(1), cy.max(1));
        let mut bl = Vec::with_capacity(bw * bh);
        for by in 0..bh {
            for bx in 0..bw {
                let b: Block = match spec.random_coefs {
                    0 => {
                        let mut px = [0f32; 64];
                        for y in 0..8 {
                            for x in 0..8 {
                                let sx = (bx * 8 + x).min(cx - 1);
                                let sy = (by * 8 + y).min(cy - 1);
                                px[y * 8 + x] = plane[sy * cx + sx] as f32 - 128.0;
                            }
                        }
                        fdct_quant(&px, &spec.quant[c.tq])
                    }
                    3 => {
                        // G-D: every AC coefficient is already significant (|v| >= 2), so a refinement scan
                        // has a full band of correction bits behind a single EOB run
                        let mut b = [0i32; 64];
                        b[0] = rng.range(-200, 200) as i32;
                        for e in b.iter_mut().skip(1) {
                            let m = 2 + rng.below(30) as i32;
                            *e = if rng.chance(1, 2) { m } else { -m };
                        }
                        b
                    }
                    k => {
                        let mut b = [0i32; 64];
                        let (dcr, acr, density) = if k == 1 {
                            (200, 20, 8)
                        } else {
                            (32000, 3000, 3)
                        };
                        b[0] = rng.range(-dcr, dcr) as i32;
                        for e in b.iter_mut().skip(1) {
                            if rng.below(density) == 0 {
                                *e = rng.range(-acr, acr) as i32;
                            }
                        }
                        if rng.chance(1, 4) {
                            let z = 1 + rng.below(63) as usize;
                            for e in b.iter_mut().skip(z) {
                                *e = 0;
                            }
                        }
                        b
                    }
                };
                bl.push(b);
            }
        }
        blocks.push(bl);
    }
    Planes { blocks, bw: bws }
}

// ---------------------------------------------------------------- token generation

struct Scan {
    comps: Vec<usize>,
    ss: usize,
    se: usize,
    ah: u32,
    al: u32,
    toks: Vec<Tok>,
}

fn emit_value(t: &mut Vec<Tok>, v: i32, n: u32) {
    if n == 0 {
        return;
    }
    let bits = if v >= 0 { v } else { v + (1 << n) - 1 };
    // n may be up to 16; Bits holds at most 24 bits per token
    t.push(Tok::Bits(bits as u32 & ((1u32 << n) - 1), n as u8));
}

fn flush_eobrun(t: &mut Vec<Tok>, eobrun: &mut u32, ac_tbl: u8, pending_bits: &mut Vec<u8>) {
    if *eobrun > 0 {
        let nbits = 31 - eobrun.leading_zeros();
        t.push(Tok::Sym(ac_tbl, (nbits << 4) as u8));
        if nbits > 0 {
            t.push(Tok::Bits(*eobrun & ((1 << nbits) - 1), nbits as u8));
        }
        *eobrun = 0;
        for &b in pending_bits.iter() {
            t.push(Tok::Bits(b as u32, 1));
        }
        pending_bits.clear();
    }
}

struct Gen<'a> {
    spec: &'a JpegSpec,
    l: &'a Layout,
    planes: &'a Planes,
}

impl Gen<'_> {
    fn mcu_list(&self, comps: &[usize]) -> Vec<Vec<(usize, usize)>> {
        // each entry = one MCU = list of (component, block index); non-interleaved scans use one block per MCU
        let mut v = vec![];
        if comps.len() == 1 {
            let ci = comps[0];
            let (w, h) = self.spec.eff_blocks(self.l, &self.spec.comps[ci]);
            for y in 0..h {
                for x in 0..w {
                    v.push(vec![(ci, y * self.planes.bw[ci] + x)]);
                }
            }
        } else {
            for my in 0..self.l.mcuy {
                for mx in 0..self.l.mcux {
                    let mut m = vec![];
                    for &ci in comps {
                        let c = &self.spec.comps[ci];
                        for y in 0..c.v {
                            for x in 0..c.h {
                                m.push((ci, (my * c.v + y) * self.planes.bw[ci] + mx * c.h + x));
                            }
                        }
                    }
                    v.push(m);
                }
            }
        }
        v
    }

    fn scan(&self, comps: &[usize], ss: usize, se: usize, ah: u32, al: u32) -> Scan {
        let mut t: Vec<Tok> = vec![];
        let mcus = self.mcu_list(comps);
        let mut dcpred = [0i32; 4];
        let mut eobrun = 0u32;
        let mut pending: Vec<u8> = vec![]; // correction bits buffered behind an EOB run
        let prog = self.spec.progressive;
        let mut count = 0usize;
        for m in &mcus {
            if self.spec.restart > 0 && count > 0 && count % self.spec.restart == 0 {
                if prog && ss > 0 {
                    let tbl = 4 + self.spec.comps[comps[0]].ta as u8;
                    flush_eobrun(&mut t, &mut eobrun, tbl, &mut pending);
                }
                t.push(Tok::Rst);
                dcpred = [0; 4];
            }
            count += 1;
            for &(ci, bi) in m {
                let c = &self.spec.comps[ci];
                let blk = &self.planes.blocks[ci][bi];
                let dct = c.td as u8;
                let act = 4 + c.ta as u8;
                if !prog {
                    let diff = blk[0] - dcpred[ci];
                    dcpred[ci] = blk[0];
                    let n = cat(diff);
                    t.push(Tok::Sym(dct, n as u8));
                    emit_value(&mut t, diff, n);
                    let mut run = 0;
                    for &v in &blk[1..] {
                        if v == 0 {
                            run += 1;
                            continue;
                        }
                        while run > 15 {
                            t.push(Tok::Sym(act, 0xf0));
                            run -= 16;
                        }
                        let n = cat(v);
                        t.push(Tok::Sym(act, ((run << 4) as u32 | n) as u8));
                        emit_value(&mut t, v, n);
                        run = 0;
                    }
                    if run > 0 {
                        t.push(Tok::Sym(act, 0));
                    }
                } else if ss == 0 {
                    if ah == 0 {
                        let v = blk[0] >> al;
                        let diff = v - dcpred[ci];
                        dcpred[ci] = v;
                        let n = cat(diff);
                        t.push(Tok::Sym(dct, n as u8));
                        emit_value(&mut t, diff, n);
                    } else {
                        t.push(Tok::Bits(((blk[0] >> al) & 1) as u32, 1));
                    }
                } else if ah == 0 {
                    // AC first scan
                    let mut run = 0usize;
                    let mut any = false;
                    for k in ss..=se {
                        let a = blk[k].unsigned_abs() >> al;
                        if a == 0 {
                            run += 1;
                            continue;
                        }
                        if !any {
                            flush_eobrun(&mut t, &mut eobrun, act, &mut pending);
                        } else {
                            // (eobrun is already flushed)
                        }
                        any = true;
                        while run > 15 {
                            t.push(Tok::Sym(act, 0xf0));
                            run -= 16;
                        }
                        let v = if blk[k] < 0 { -(a as i32) } else { a as i32 };
                        let n = cat(v);
                        t.push(Tok::Sym(act, ((run << 4) as u32 | n) as u8));
                        emit_value(&mut t, v, n);
                        run = 0;
                    }
                    if run > 0 {
                        eobrun += 1;
                        if eobrun == 0x7fff {
                            flush_eobrun(&mut t, &mut eobrun, act, &mut pending);
                        }
                    }
                } else {
                    // AC refinement scan (port of the libjpeg-style algorithm)
                    let absv: Vec<u32> = (0..64)
                        .map(|k| {
                            if k >= ss && k <= se {
                                blk[k].unsigned_abs() >> al
                            } else {
                                0
                            }
                        })
                        .collect();
                    let mut eob = 0usize;
                    for k in ss..=se {
                        if absv[k] == 1 {
                            eob = k;
                        }
                    }
                    let mut run = 0usize;
                    let mut br: Vec<u8> = vec![];
                    for k in ss..=se {
                        let temp = absv[k];
                        if temp == 0 {
                            run += 1;
                            continue;
                        }
                        while run > 15 && k <= eob {
                            flush_eobrun(&mut t, &mut eobrun, act, &mut pending);
                            t.push(Tok::Sym(act, 0xf0));
                            run -= 16;
                            for &b in br.iter() {
                                t.push(Tok::Bits(b as u32, 1));
                            }
                            br.clear();
                        }
                        if temp > 1 {
                            br.push((temp & 1) as u8);
                            continue;
                        }
                        flush_eobrun(&mut t, &mut eobrun, act, &mut pending);
                        t.push(Tok::Sym(act, ((run << 4) + 1) as u8));
                        t.push(Tok::Bits(if blk[k] < 0 { 0 } else { 1 }, 1));
                        for &b in br.iter() {
                            t.push(Tok::Bits(b as u32, 1));
                        }
                        br.clear();
                        run = 0;
                    }
                    if run > 0 || !br.is_empty() {
                        eobrun += 1;
                        pending.extend_from_slice(&br);
                        if eobrun == 0x7fff || pending.len() > 900 {
                            flush_eobrun(&mut t, &mut eobrun, act, &mut pending);
                        }
                    }
                }
            }
        }
        if prog && ss > 0 {
            let tbl = 4 + self.spec.comps[comps[0]].ta as u8;
            flush_eobrun(&mut t, &mut eobrun, tbl, &mut pending);
        }
        Scan {
            comps: comps.to_vec(),
            ss,
            se,
            ah,
            al,
            toks: t,
        }
    }
}

// ---------------------------------------------------------------- Huffman tables and bit output

#[derive(Clone)]
struct Table {
    bits: [u8; 17],
    vals: Vec<u8>,
    code: [u32; 256],
    len: [u8; 256],
}

fn build_table(freq_in: &[u64; 256], rng: &mut Rng, flat: bool) -> Table {
    let mut freq = [0i64; 257];
    let mut used = 0;
    for i in 0..256 {
        freq[i] = freq_in[i] as i64;
        if freq[i] > 0 {
            used += 1;
        }
        if flat {
            // give every unused symbol a small weight: longer, fuller tables (slow decode path coverage)
            if freq[i] == 0 && rng.chance(1, 2) {
                freq[i] = 1 + rng.below(3) as i64;
                used += 1;
            }
        }
    }
    if used == 0 {
        freq[0] = 1;
    }
    freq[256] = 1; // reserved code point so that no real symbol gets the all-ones code
    let mut codesize = [0usize; 257];
    let mut others = [-1i32; 257];
    loop {
        let mut c1 = -1i32;
        let mut v = i64::MAX;
        for i in 0..=256 {
            if freq[i] > 0 && freq[i] <= v {
                v = freq[i];
                c1 = i as i32;
            }
        }
        let mut c2 = -1i32;
        v = i64::MAX;
        for i in 0..=256 {
            if freq[i] > 0 && freq[i] <= v && i as i32 != c1 {
                v = freq[i];
                c2 = i as i32;
            }
        }
        if c2 < 0 {
            break;
        }
        freq[c1 as usize] += freq[c2 as usize];
        freq[c2 as usize] = 0;
        codesize[c1 as usize] += 1;
        while others[c1 as usize] >= 0 {
            c1 = others[c1 as usize];
            codesize[c1 as usize] += 1;
        }
        others[c1 as usize] = c2;
        codesize[c2 as usize] += 1;
        while others[c2 as usize] >= 0 {
            c2 = others[c2 as usize];
            codesize[c2 as usize] += 1;
        }
    }
    let mut bits = [0i32; 64];
    for &cs in codesize.iter() {
        if cs > 0 {
            bits[cs.min(63)] += 1;
        }
    }
    for i in (17..64).rev() {
        while bits[i] > 0 {
            let mut j = i - 2;
            while bits[j] == 0 {
                j -= 1;
            }
            bits[i] -= 2;
            bits[i - 1] += 1;
            bits[j + 1] += 2;
            bits[j] -= 1;
        }
    }
    let mut i = 16;
    while bits[i] == 0 {
        i -= 1;
    }
    bits[i] -= 1; // remove the reserved code point
    let mut t = Table {
        bits: [0; 17],
        vals: vec![],
        code: [0; 256],
        len: [0; 256],
    };
    for i in 1..=16 {
        t.bits[i] = bits[i] as u8;
    }
    for len in 1..=32 {
        for s in 0..256 {
            if codesize[s] == len {
                t.vals.push(s as u8);
            }
        }
    }
    // assign canonical codes
    let mut code = 0u32;
    let mut k = 0usize;
    for l in 1..=16usize {
        for _ in 0..t.bits[l] {
            let s = t.vals[k] as usize;
            t.code[s] = code;
            t.len[s] = l as u8;
            code += 1;
            k += 1;
        }
        code <<= 1;
    }
    t
}

struct BitW {
    out: Vec<u8>,
    acc: u32,
    n: u32,
}
impl BitW {
    fn put(&mut self, v: u32, n: u8) {
        for i in (0..n).rev() {
            self.acc = (self.acc << 1) | ((v >> i) & 1);
            self.n += 1;
            if self.n == 8 {
                let b = self.acc as u8;
                self.out.push(b);
                if b == 0xff {
                    self.out.push(0);
                }
                self.acc = 0;
                self.n = 0;
            }
        }
    }
    fn flush(&mut self) {
        while self.n != 0 {
            self.put(1, 1);
        }
    }
}

fn seg(out: &mut Vec<u8>, marker: u8, body: &[u8]) {
    out.push(0xff);
    out.push(marker);
    let l = body.len() + 2;
    out.push((l >> 8) as u8);
    out.push(l as u8);
    out.extend_from_slice(body);
}

/// A6f G-B: rewrite a table as the 256-symbol table of the A6d proposal. The `k` symbols the scan actually emits keep
/// the first `k` codes of length 8, the `256 - k` fillers get length 9 (a valid prefix code, and `k <= 255` because the
/// counts are bytes). The DHT then declares `n == 256` and writes its last symbol slot, the state `jpeg.rs:279:26` guards.
fn widen_table(t: &Table) -> Option<Table> {
    let k = t.vals.len();
    if k == 0 || k >= 256 {
        return None;
    }
    let mut vals = t.vals.clone();
    for s in 0..=255u8 {
        if vals.len() == 256 {
            break;
        }
        if !vals.contains(&s) {
            vals.push(s);
        }
    }
    if vals.len() != 256 {
        return None;
    }
    let mut bits = [0u8; 17];
    bits[8] = k as u8;
    bits[9] = (256 - k) as u8;
    let mut w = Table {
        bits,
        vals,
        code: [0; 256],
        len: [0; 256],
    };
    let (mut code, mut idx) = (0u32, 0usize);
    for l in 1..=16usize {
        for _ in 0..w.bits[l] {
            let s = w.vals[idx] as usize;
            w.code[s] = code;
            w.len[s] = l as u8;
            code += 1;
            idx += 1;
        }
        code <<= 1;
    }
    Some(w)
}

/// Build a complete JPEG file from the spec.
pub fn build(rng: &mut Rng, spec: &JpegSpec) -> Vec<u8> {
    let l = spec.layout();
    let planes = make_planes(rng, spec, &l);
    let g = Gen {
        spec,
        l: &l,
        planes: &planes,
    };
    let nc = spec.comps.len();
    // scan script
    let mut scans: Vec<Scan> = vec![];
    if !spec.progressive {
        // G-C: a baseline scan with non-zero `succ_high` / `succ_low` (both sides reject it in the SOS test)
        let (ah, al) = if spec.succ_extreme {
            (*rng.pick(&[1u32, 13, 14]), *rng.pick(&[0u32, 1, 13]))
        } else {
            (0, 0)
        };
        if spec.interleave_baseline || nc == 1 {
            let all: Vec<usize> = (0..nc).collect();
            scans.push(g.scan(&all, 0, 63, ah, al));
        } else {
            for c in 0..nc {
                scans.push(g.scan(&[c], 0, 63, ah, al));
            }
        }
    } else {
        let al_dc = if spec.succ_extreme {
            *rng.pick(&[0u32, 1, 12, 13, 14, 15])
        } else {
            rng.below(4) as u32
        };
        let all: Vec<usize> = (0..nc).collect();
        if nc > 1 && rng.chance(2, 3) {
            scans.push(g.scan(&all, 0, 0, 0, al_dc));
        } else {
            for c in 0..nc {
                scans.push(g.scan(&[c], 0, 0, 0, al_dc));
            }
        }
        for c in 0..nc {
            if spec.ref_drain {
                // G-D: one full band whose coefficients are all significant already: the refinement scan emits only
                // correction bits (a single EOB run), so the decoder walks the band one bit per coefficient
                scans.push(g.scan(&[c], 1, 63, 0, 0));
                scans.push(g.scan(&[c], 1, 63, 1, 0));
                continue;
            }
            if spec.succ_extreme {
                // G-C: `succ_high` / `succ_low` at the 13 boundary (13 is accepted by both sides, 14 and 15 are not)
                let ah = *rng.pick(&[0u32, 1, 12, 13, 14, 15]);
                let al = *rng.pick(&[0u32, 1, 12, 13, 14, 15]);
                scans.push(g.scan(&[c], 1, 63, ah, al));
                continue;
            }
            let al = rng.below(4) as u32;
            // partition 1..=63 into bands
            let mut cuts = vec![1usize];
            let mut p = 1;
            while p < 63 {
                let span = if rng.chance(1, 2) { 62 } else { 12 };
                p += 1 + rng.below(span) as usize;
                if p <= 63 {
                    cuts.push(p);
                }
            }
            cuts.push(64);
            cuts.dedup();
            for wnd in cuts.windows(2) {
                let (ss, se) = (wnd[0], wnd[1] - 1);
                scans.push(g.scan(&[c], ss, se, 0, al));
                for a in (0..al).rev() {
                    scans.push(g.scan(&[c], ss, se, a + 1, a));
                }
            }
        }
        if spec.succ_extreme {
            // G-C: one DC refinement scan with an extreme `succ_high` / `succ_low`
            let ah = *rng.pick(&[1u32, 12, 13, 14, 15]);
            let al = *rng.pick(&[0u32, 1, 12, 13]);
            scans.push(g.scan(&all, 0, 0, ah, al));
        } else {
            for a in (0..al_dc).rev() {
                if nc > 1 && rng.chance(1, 2) {
                    scans.push(g.scan(&all, 0, 0, a + 1, a));
                } else {
                    for c in 0..nc {
                        scans.push(g.scan(&[c], 0, 0, a + 1, a));
                    }
                }
            }
        }
        // a random reordering that keeps the order within each (component, band) chain: swap adjacent independent scans
        for _ in 0..rng.below(6) {
            if scans.len() > 2 {
                let i = 1 + rng.below(scans.len() as u64 - 2) as usize;
                let (a, b) = (&scans[i], &scans[i + 1]);
                if a.ss > 0 && b.ss > 0 && (a.comps != b.comps || a.se < b.ss || b.se < a.ss) {
                    scans.swap(i, i + 1);
                }
            }
        }
    }
    // frequencies per table
    let mut freq = vec![[0u64; 256]; 8];
    for s in &scans {
        for t in &s.toks {
            if let Tok::Sym(tb, sy) = t {
                freq[*tb as usize][*sy as usize] += 1;
            }
        }
    }
    let mut tables: Vec<Option<Table>> = (0..8)
        .map(|i| {
            if freq[i].iter().any(|&f| f > 0) {
                Some(build_table(&freq[i], rng, spec.flat_tables))
            } else {
                None
            }
        })
        .collect();
    if spec.full_dht {
        // G-B: the A6d proposal's "DHTs that declare all 256 symbols": one table is widened to `n == 256`
        let pick = (0..8)
            .filter(|&i| {
                tables[i]
                    .as_ref()
                    .is_some_and(|t| !t.vals.is_empty() && t.vals.len() < 256)
            })
            .max_by_key(|&i| tables[i].as_ref().map_or(0, |t| t.vals.len()));
        if let Some(i) = pick {
            if let Some(t) = tables[i].take() {
                tables[i] = Some(widen_table(&t).unwrap_or(t));
            }
        }
    }
    // file
    let mut out = SOI.to_vec();
    if spec.jfif {
        seg(&mut out, 0xe0, b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0");
    }
    if let Some(t) = spec.adobe {
        seg(
            &mut out,
            0xee,
            &[b'A', b'd', b'o', b'b', b'e', 0, 100, 0, 0, 0, 0, t],
        );
    }
    if spec.extra_segments {
        seg(&mut out, 0xfe, b"generated");
        seg(&mut out, 0xe1, &[0, 1, 2, 3]);
    }
    if spec.short_segments {
        // G-E: minimum-length COM / APPn segments (length 2, no payload)
        seg(&mut out, 0xfe, &[]);
        seg(&mut out, 0xe0, &[]);
    }
    let used_q: Vec<usize> = {
        let mut u: Vec<usize> = spec.comps.iter().map(|c| c.tq).collect();
        u.sort();
        u.dedup();
        u
    };
    for &q in &used_q {
        let mut b = vec![((spec.quant16 as u8) << 4) | q as u8];
        for &z in ZZ.iter() {
            let v = spec.quant[q][z];
            if spec.quant16 {
                b.push((v >> 8) as u8);
            }
            b.push(v as u8);
        }
        seg(&mut out, 0xdb, &b);
    }
    // SOF
    let mut b = vec![
        8u8,
        (spec.h >> 8) as u8,
        spec.h as u8,
        (spec.w >> 8) as u8,
        spec.w as u8,
        nc as u8,
    ];
    for c in &spec.comps {
        b.extend_from_slice(&[c.id, ((c.h << 4) | c.v) as u8, c.tq as u8]);
    }
    seg(&mut out, spec.sof_marker, &b);
    for (i, t) in tables.iter().enumerate() {
        if let Some(t) = t {
            let mut b = vec![(((i / 4) << 4) | (i % 4)) as u8];
            b.extend_from_slice(&t.bits[1..17]);
            b.extend_from_slice(&t.vals);
            seg(&mut out, 0xc4, &b);
        }
    }
    if spec.restart > 0 {
        seg(
            &mut out,
            0xdd,
            &[(spec.restart >> 8) as u8, spec.restart as u8],
        );
    }
    for s in &scans {
        let mut b = vec![s.comps.len() as u8];
        for &ci in &s.comps {
            let c = &spec.comps[ci];
            b.push(c.id);
            b.push(((c.td << 4) | c.ta) as u8);
        }
        b.extend_from_slice(&[s.ss as u8, s.se as u8, ((s.ah << 4) | s.al) as u8]);
        seg(&mut out, 0xda, &b);
        let mut w = BitW {
            out: vec![],
            acc: 0,
            n: 0,
        };
        let mut rst = 0u8;
        for t in &s.toks {
            match *t {
                Tok::Sym(tb, sy) => {
                    let tab = tables[tb as usize].as_ref().unwrap();
                    w.put(tab.code[sy as usize], tab.len[sy as usize]);
                }
                Tok::Bits(v, n) => w.put(v, n),
                Tok::Rst => {
                    w.flush();
                    w.out.push(0xff);
                    w.out.push(0xd0 + (rst & 7));
                    rst = rst.wrapping_add(1);
                }
            }
        }
        w.flush();
        out.extend_from_slice(&w.out);
    }
    out.extend_from_slice(&[0xff, 0xd9]);
    out
}

// ---------------------------------------------------------------- mutators

#[derive(Clone, Debug)]
struct Seg {
    marker: u8,
    start: usize,   // offset of 0xff
    hdr_end: usize, // end of marker+length+body
    end: usize,     // end including entropy data
}

fn parse_segments(d: &[u8]) -> Vec<Seg> {
    let mut v = vec![];
    let mut i = 0;
    while i + 1 < d.len() {
        if d[i] != 0xff || d[i + 1] == 0 || d[i + 1] == 0xff {
            i += 1;
            continue;
        }
        let m = d[i + 1];
        let start = i;
        if m == 0xd8 || m == 0xd9 || (0xd0..=0xd7).contains(&m) || m == 0x01 {
            v.push(Seg {
                marker: m,
                start,
                hdr_end: i + 2,
                end: i + 2,
            });
            i += 2;
            continue;
        }
        if i + 3 >= d.len() {
            break;
        }
        let len = ((d[i + 2] as usize) << 8) | d[i + 3] as usize;
        let hdr_end = (i + 2 + len).min(d.len());
        let mut end = hdr_end;
        if m == 0xda {
            // entropy data up to the next marker that is not a stuffed zero / RST
            let mut j = hdr_end;
            while j + 1 < d.len() {
                if d[j] == 0xff
                    && d[j + 1] != 0
                    && !(0xd0..=0xd7).contains(&d[j + 1])
                    && d[j + 1] != 0xff
                {
                    break;
                }
                j += 1;
            }
            end = j.min(d.len());
        }
        v.push(Seg {
            marker: m,
            start,
            hdr_end,
            end,
        });
        i = end.max(i + 2);
    }
    v
}

fn sof_pixels(d: &[u8]) -> Option<u64> {
    let segs = parse_segments(d);
    for s in segs {
        if matches!(s.marker, 0xc0..=0xc2) && s.start + 9 < d.len() {
            let h = ((d[s.start + 5] as u64) << 8) | d[s.start + 6] as u64;
            let w = ((d[s.start + 7] as u64) << 8) | d[s.start + 8] as u64;
            let n = d[s.start + 9] as u64;
            return Some(w * h * n.max(1));
        }
    }
    None
}

const BOUNDARY: [u8; 10] = [0, 1, 2, 7, 8, 15, 0x7f, 0x80, 0xfe, 0xff];

/// One structure-aware mutation pass (1..=3 operations).
pub fn mutate_jpeg(rng: &mut Rng, src: &[u8]) -> Vec<u8> {
    let mut d = src.to_vec();
    for _ in 0..1 + rng.below(3) {
        let segs = parse_segments(&d);
        if segs.is_empty() || d.len() < 8 {
            break;
        }
        match rng.below(20) {
            0 => {
                // delete a segment (header only)
                let s = rng.pick(&segs).clone();
                if s.marker != 0xd8 {
                    d.drain(s.start..s.hdr_end.min(d.len()));
                }
            }
            1 => {
                // duplicate a segment (incl. entropy data)
                let s = rng.pick(&segs).clone();
                let chunk = d[s.start..s.end.min(d.len())].to_vec();
                let at = rng.pick(&segs).start;
                for (k, b) in chunk.iter().enumerate() {
                    d.insert(at + k, *b);
                }
            }
            2 => {
                // swap two segments' positions
                let (a, b) = (rng.pick(&segs).clone(), rng.pick(&segs).clone());
                if a.start < b.start && a.end <= b.start {
                    let pa = d[a.start..a.end].to_vec();
                    let pb = d[b.start..b.end.min(d.len())].to_vec();
                    let mid = d[a.end..b.start].to_vec();
                    let mut n = d[..a.start].to_vec();
                    n.extend(pb);
                    n.extend(mid);
                    n.extend(pa);
                    n.extend_from_slice(&d[b.end.min(d.len())..]);
                    d = n;
                }
            }
            3..=7 => {
                // overwrite a byte inside a header segment with a boundary value
                let hs: Vec<_> = segs
                    .iter()
                    .filter(|s| s.marker != 0xd8 && s.hdr_end > s.start + 4)
                    .collect();
                if let Some(s) = hs.get(rng.below(hs.len().max(1) as u64) as usize) {
                    let k = s.start + 4 + rng.below((s.hdr_end - s.start - 4) as u64) as usize;
                    if k < d.len() {
                        let rb = rng.byte();
                        let bb = BOUNDARY[rng.below(10) as usize];
                        d[k] = *rng.pick(&[bb, rb]);
                    }
                }
            }
            8 => {
                // segment length field (a COM / APPn segment to the minimum length 2 = no payload, G-E)
                let s = rng.pick(&segs).clone();
                if s.start + 3 < d.len() && s.marker != 0xd8 && s.marker != 0xd9 {
                    let l = ((d[s.start + 2] as i32) << 8) | d[s.start + 3] as i32;
                    let nl = if matches!(s.marker, 0xe0..=0xef | 0xfe) && rng.chance(1, 3) {
                        2
                    } else {
                        (l + *rng.pick(&[-3i32, -2, -1, 1, 2, 3, 17, 64])).clamp(0, 65535)
                    };
                    d[s.start + 2] = (nl >> 8) as u8;
                    d[s.start + 3] = nl as u8;
                }
            }
            9 | 10 => {
                // bit flips in entropy-coded data
                let ss: Vec<_> = segs
                    .iter()
                    .filter(|s| s.marker == 0xda && s.end > s.hdr_end)
                    .collect();
                if let Some(s) = ss.get(rng.below(ss.len().max(1) as u64) as usize) {
                    for _ in 0..1 + rng.below(4) {
                        let k = s.hdr_end + rng.below((s.end - s.hdr_end) as u64) as usize;
                        if k < d.len() {
                            d[k] ^= 1 << rng.below(8);
                        }
                    }
                }
            }
            11 => {
                let n = rng.below(d.len() as u64 + 1) as usize;
                d.truncate(n);
            }
            12 => {
                // insert RST marker / stray marker in the entropy data
                let ss: Vec<_> = segs
                    .iter()
                    .filter(|s| s.marker == 0xda && s.end > s.hdr_end)
                    .collect();
                if let Some(s) = ss.get(rng.below(ss.len().max(1) as u64) as usize) {
                    let k = s.hdr_end + rng.below((s.end - s.hdr_end) as u64 + 1) as usize;
                    let m = *rng.pick(&[
                        0xd0u8, 0xd1, 0xd2, 0xd7, 0xd9, 0xda, 0xc4, 0xdd, 0x00, 0xff, 0xe0, 0xdc,
                    ]);
                    if k <= d.len() {
                        d.insert(k, m);
                        d.insert(k, 0xff);
                    }
                }
            }
            13 => {
                // change a marker byte
                let s = rng.pick(&segs).clone();
                if s.marker != 0xd8 && s.start + 1 < d.len() {
                    d[s.start + 1] = *rng.pick(&[
                        0xc0u8, 0xc1, 0xc2, 0xc3, 0xc4, 0xc9, 0xca, 0xda, 0xdb, 0xdd, 0xdc, 0xe0,
                        0xee, 0xfe, 0xd9, 0x01, 0x02,
                    ]);
                }
            }
            14 => {
                // SOF dimensions to boundary values
                if let Some(s) = segs
                    .iter()
                    .find(|s| matches!(s.marker, 0xc0..=0xc2))
                    .cloned()
                {
                    if s.start + 8 < d.len() {
                        let v = *rng.pick(&[
                            0u16, 1, 7, 8, 9, 255, 256, 257, 1000, 4096, 16384, 32767, 32768, 65535,
                        ]);
                        let off = if rng.chance(1, 2) { 5 } else { 7 };
                        d[s.start + off] = (v >> 8) as u8;
                        d[s.start + off + 1] = v as u8;
                    }
                }
            }
            15 => {
                // sampling factors / quant selector / component id of a frame component
                if let Some(s) = segs
                    .iter()
                    .find(|s| matches!(s.marker, 0xc0..=0xc2))
                    .cloned()
                {
                    let n = if s.start + 9 < d.len() {
                        d[s.start + 9] as usize
                    } else {
                        0
                    };
                    if n > 0 && n <= 4 {
                        let ci = rng.below(n as u64) as usize;
                        let base = s.start + 10 + ci * 3;
                        if base + 2 < d.len() {
                            match rng.below(3) {
                                0 => d[base] = rng.byte() % 8,
                                1 => d[base + 1] = ((rng.below(6) as u8) << 4) | rng.below(6) as u8,
                                _ => d[base + 2] = rng.below(6) as u8,
                            }
                        }
                    }
                }
            }
            16 => {
                // SOS parameters
                let ss: Vec<_> = segs.iter().filter(|s| s.marker == 0xda).collect();
                if let Some(s) = ss.get(rng.below(ss.len().max(1) as u64) as usize) {
                    if s.hdr_end > s.start + 5 {
                        let k = s.start + 4 + rng.below((s.hdr_end - s.start - 4) as u64) as usize;
                        if k < d.len() {
                            d[k] = *rng.pick(&[
                                0u8, 1, 2, 3, 13, 14, 15, 63, 64, 0x10, 0x11, 0x21, 0x33, 0xff,
                            ]);
                        }
                    }
                }
            }
            17 => {
                // insert a DNL / DRI / junk segment before SOS
                let at = segs
                    .iter()
                    .find(|s| s.marker == 0xda)
                    .map(|s| s.start)
                    .unwrap_or(d.len());
                let (m, body): (u8, Vec<u8>) = match rng.below(4) {
                    0 => (0xdc, vec![0, rng.byte() % 3, rng.byte()]),
                    1 => (0xdd, vec![0, rng.byte() % 4]),
                    2 => (
                        0xee,
                        b"Adobe\0\0\0\0\0\0\0"
                            .iter()
                            .copied()
                            .chain([rng.byte() % 4])
                            .collect(),
                    ),
                    _ => (0xe0, b"JFIF\0".to_vec()),
                };
                let mut s = vec![];
                seg(&mut s, m, &body);
                if m == 0xdc {
                    s[3] = 4;
                }
                for (k, b) in s.iter().enumerate() {
                    d.insert(at + k, *b);
                }
            }
            18 => {
                // junk / extra markers after EOI or before it
                let at = d.len().saturating_sub(rng.below(3) as usize);
                let n = rng.below(6) as usize;
                for _ in 0..n {
                    let rb = rng.byte();
                    d.insert(at.min(d.len()), *rng.pick(&[0xffu8, 0x00, 0xd9, 0xd8, rb]));
                }
            }
            _ => {
                // DHT / DQT contents
                let hs: Vec<_> = segs
                    .iter()
                    .filter(|s| s.marker == 0xc4 || s.marker == 0xdb)
                    .collect();
                if let Some(s) = hs.get(rng.below(hs.len().max(1) as u64) as usize) {
                    if s.hdr_end > s.start + 5 {
                        for _ in 0..1 + rng.below(3) {
                            let k =
                                s.start + 4 + rng.below((s.hdr_end - s.start - 4) as u64) as usize;
                            if k < d.len() {
                                d[k] = rng.byte();
                            }
                        }
                    }
                }
            }
        }
    }
    // keep per-case cost bounded: reject mutations that declare a large (but not overflowing) image
    if let Some(px) = sof_pixels(&d) {
        if px > (1 << 22) && px < (1 << 31) {
            return src.to_vec();
        }
    }
    d
}
