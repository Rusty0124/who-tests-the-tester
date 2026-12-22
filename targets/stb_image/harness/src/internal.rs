//! Request generators for the internal-function ops (size helpers, `Ctx` primitives, `convert_format`, HDR/LDR
//! conversion) and for the boundary cases that the generic PNG generators never reach (huge dimensions, IDAT
//! length limit, stored/fixed deflate blocks at every bit alignment, exact-fit and zero-size zlib buffers).
//! Every request is answered by the sanitized upstream C (`oracle/worker_core.h: special_op`) and compared.

use crate::pnggen;
use crate::protocol::*;
use crate::rng::Rng;

const EDGE: [i32; 40] = [
    0,
    1,
    -1,
    2,
    3,
    4,
    5,
    7,
    8,
    255,
    256,
    257,
    32766,
    32767,
    32768,
    32769,
    -32767,
    -32768,
    -32769,
    46340,
    46341,
    65535,
    65536,
    65537,
    1 << 30,
    (1 << 30) - 1,
    (1 << 30) + 1,
    i32::MAX,
    i32::MAX - 1,
    i32::MAX / 2,
    i32::MAX / 2 + 1,
    i32::MAX / 3,
    i32::MAX / 3 + 1,
    i32::MIN,
    i32::MIN + 1,
    i32::MIN / 2,
    -(1 << 30),
    1 << 24,
    1 << 16,
    1 << 15,
];

fn helper_req(which: i32, args: &[i32]) -> Request {
    let mut d = vec![];
    for a in args {
        d.extend_from_slice(&a.to_le_bytes());
    }
    let mut r = Request::new(OP_HELPER, d);
    r.aux = which;
    r
}

/// Exhaustive over the edge values for the 2-argument helpers, exhaustive-on-a-subset / random for the longer ones.
pub fn helper_requests(rng: &mut Rng) -> Vec<Request> {
    let mut v = vec![];
    for which in [0, 1, 5, 6] {
        for &a in &EDGE {
            for &b in &EDGE {
                v.push(helper_req(which, &[a, b]));
            }
        }
    }
    for &a in &EDGE[..24] {
        for &b in &EDGE[..24] {
            for &c in &EDGE[..24] {
                v.push(helper_req(2, &[a, b, c]));
            }
        }
    }
    let small = [
        0,
        1,
        2,
        7,
        255,
        65535,
        65536,
        1 << 30,
        i32::MAX,
        i32::MIN,
        -1,
        46341,
        1 << 15,
        1 << 16,
    ];
    for &a in &small {
        for &b in &small {
            for &c in &small {
                for &d in &small {
                    v.push(helper_req(3, &[a, b, c, d]));
                }
            }
        }
    }
    for _ in 0..30_000 {
        let mut a = [0i32; 5];
        for x in a.iter_mut() {
            *x = if rng.chance(2, 3) {
                *rng.pick(&EDGE)
            } else {
                rng.next_u64() as i32 >> rng.below(31)
            };
        }
        v.push(helper_req(4, &a));
        v.push(helper_req(3, &a[..4]));
        v.push(helper_req(2, &a[..3]));
    }
    v
}

/// A random script on the input primitives, in memory or callback mode.
pub fn ctx_request(rng: &mut Rng) -> Request {
    let steps = 1 + rng.below(40) as usize;
    let mut script = vec![];
    for _ in 0..steps {
        let op = match rng.below(20) {
            0..=3 => 0,
            4 => 1,
            5 => 2,
            6..=7 => 3,
            8..=9 => 4,
            10..=12 => 5,
            13..=14 => 6,
            15 => 10,
            16 => 7,
            17 => 8,
            _ => 9,
        };
        script.extend_from_slice(&[op, rng.byte()]);
    }
    let n = match rng.below(4) {
        0 => rng.below(8),
        1 => rng.below(140),
        _ => rng.below(900),
    } as usize;
    let mut data = script.clone();
    data.extend((0..n).map(|_| if rng.chance(1, 8) { 0 } else { rng.byte() }));
    let mut r = Request::new(OP_CTX, data);
    r.aux = script.len() as i32;
    r.mode = if rng.chance(1, 2) { MODE_MEM } else { MODE_CB };
    if r.mode == MODE_CB {
        r.sched = crate::cases::random_sched(rng);
    }
    r
}

fn rand_pixels(rng: &mut Rng, n: usize) -> Vec<u8> {
    (0..n).map(|_| rng.byte()).collect()
}

/// `convert_format` / `convert_format16`: every valid (img_n, req_comp) pair on small images, plus 8-bit sizes whose
/// `req_comp*x*y` overflows `int` (C: NULL "outofmem" before touching the data).
pub fn convfmt_requests(rng: &mut Rng) -> Vec<Request> {
    let mut v = vec![];
    for img_n in 1..=4i32 {
        for req in 1..=4i32 {
            for (x, y) in [(1u32, 1u32), (2, 3), (5, 1), (1, 7), (4, 4), (3, 5)] {
                for op in [OP_CONVFMT, OP_CONVFMT16] {
                    let esz = if op == OP_CONVFMT { 1 } else { 2 };
                    let mut d = vec![];
                    d.extend_from_slice(&x.to_le_bytes());
                    d.extend_from_slice(&y.to_le_bytes());
                    d.extend(rand_pixels(rng, (img_n as usize) * (x * y) as usize * esz));
                    let mut r = Request::new(op, d);
                    r.aux = img_n;
                    r.aux2 = req;
                    v.push(r);
                }
            }
        }
    }
    for img_n in 1..=4i32 {
        for req in 1..=4i32 {
            if req == img_n {
                continue;
            }
            for (x, y) in [
                (1u32 << 16, 1u32 << 16),
                (1 << 15, 1 << 16),
                (0x7fff_ffff, 2),
                (2, 0x7fff_ffff),
                (0x8000_0000, 1),
                (1, 0x8000_0000),
                (0xffff_ffff, 0xffff_ffff),
                ((i32::MAX / req) as u32 + 1, 1),
                (1, (i32::MAX / req) as u32 + 1),
                (46341, 46341),
            ] {
                let mut d = vec![];
                d.extend_from_slice(&x.to_le_bytes());
                d.extend_from_slice(&y.to_le_bytes());
                d.extend(rand_pixels(rng, 16));
                let mut r = Request::new(OP_CONVFMT, d);
                r.aux = img_n;
                r.aux2 = req;
                v.push(r);
            }
        }
    }
    v
}

fn gamma_pick(rng: &mut Rng, r: &mut Request) {
    r.gamma = [
        *rng.pick(&[2.2f32, 1.0, 0.5, 3.0]),
        *rng.pick(&[1.0f32, 2.0, 0.25]),
        *rng.pick(&[2.2f32, 1.0, 1.7]),
        *rng.pick(&[1.0f32, 3.0, 0.5, 0.2]),
    ];
}

/// `hdr_to_ldr` (colour channels non-negative: a negative base with a fractional exponent is NaN, whose int cast is UB in C)
/// and `ldr_to_hdr`.
pub fn hdr_requests(rng: &mut Rng) -> Vec<Request> {
    let mut v = vec![];
    for _ in 0..4000 {
        let (x, y, comp) = (
            1 + rng.below(6) as i32,
            1 + rng.below(5) as i32,
            1 + rng.below(4) as i32,
        );
        let n = (x * y * comp) as usize;
        let mut f = vec![];
        for i in 0..n {
            let alpha = comp % 2 == 0 && (i as i32 % comp) == comp - 1;
            let base = match rng.below(8) {
                0 => 0.0,
                1 => 1.0,
                2 => 1000.0,
                3 => 1e30,
                4 => 1.0 / 255.0,
                _ => (rng.below(3000) as f32) / 1000.0,
            };
            let val = if alpha && rng.chance(1, 4) {
                -base
            } else {
                base
            };
            f.extend_from_slice(&val.to_le_bytes());
        }
        let mut r = Request::new(OP_H2L, f);
        r.aux = x;
        r.aux2 = y;
        r.req_comp = comp as i8;
        gamma_pick(rng, &mut r);
        v.push(r);
        let mut l = Request::new(OP_L2H, rand_pixels(rng, n));
        l.aux = x;
        l.aux2 = y;
        l.req_comp = comp as i8;
        gamma_pick(rng, &mut l);
        v.push(l);
    }
    // size overflow: C returns NULL "outofmem" before reading the data
    for (x, y, comp) in [
        (65536, 65536, 1),
        (1 << 30, 2, 1),
        (46341, 46341, 1),
        (1 << 29, 1, 4),
        (1 << 29, 2, 2),
        (-1, 1, 1),
        (1, -5, 3),
    ] {
        for op in [OP_H2L, OP_L2H] {
            let mut r = Request::new(op, vec![0; 16]);
            r.aux = x;
            r.aux2 = y;
            r.req_comp = comp;
            v.push(r);
        }
    }
    v
}

/// PNGs with boundary dimensions (`1<<30 / x / n` thresholds, `STBI_MAX_DIMENSIONS`) and IDAT length limits. Memory
/// stays virtual because the image data is missing or tiny.
pub fn dims_requests(rng: &mut Rng) -> Vec<Request> {
    let mut v = vec![];
    let t: u64 = 1 << 30;
    let widths: [u64; 14] = [
        1,
        2,
        3,
        4,
        5,
        7,
        8,
        16,
        256,
        1024,
        32768,
        65536,
        1 << 20,
        1 << 24,
    ];
    let push_png = |v: &mut Vec<Request>,
                    rng: &mut Rng,
                    w: u32,
                    h: u32,
                    depth: u8,
                    color: u8,
                    il: u8,
                    idat: Option<Vec<u8>>| {
        let mut p = pnggen::SIG.to_vec();
        p.extend(pnggen::chunk(
            b"IHDR",
            &pnggen::ihdr(w, h, depth, color, 0, 0, il),
        ));
        if color == 3 {
            let pal: Vec<u8> = (0..(3 * (1 << depth.min(8)))).map(|_| rng.byte()).collect();
            p.extend(pnggen::chunk(b"PLTE", &pal));
        }
        if let Some(z) = idat {
            p.extend(pnggen::chunk(b"IDAT", &z));
            p.extend(pnggen::chunk(b"IEND", &[]));
        }
        for (op, rc) in [(OP_INFO, 0i8), (OP_LOAD8, 0), (OP_LOAD8, 4), (OP_LOAD16, 3)] {
            let mut r = Request::new(op, p.clone());
            r.req_comp = rc;
            v.push(r);
        }
    };
    for &w in &widths {
        for n in [1u64, 2, 3, 4] {
            let h0 = (t / w / n).max(1);
            for h in [h0.saturating_sub(1).max(1), h0, h0 + 1] {
                if w > (1 << 24) || h > (1 << 24) {
                    continue;
                }
                let (color, depth) = match n {
                    1 => (0u8, *rng.pick(&[8u8, 16])),
                    2 => (4, *rng.pick(&[8, 16])),
                    3 => (2, *rng.pick(&[8, 16])),
                    _ => (6, *rng.pick(&[8, 16])),
                };
                let il = rng.below(2) as u8;
                let idat = if rng.chance(1, 2) {
                    Some(pnggen::compress(&[0u8; 64], 6, true))
                } else {
                    None
                };
                push_png(&mut v, rng, w as u32, h as u32, depth, color, il, idat);
            }
        }
        // palette images (pal_img_n up to 4 in the size check)
        let h0 = (t / w / 4).max(1);
        for h in [h0.saturating_sub(1).max(1), h0, h0 + 1] {
            if h <= (1 << 24) {
                let il = rng.below(2) as u8;
                push_png(&mut v, rng, w as u32, h as u32, 8, 3, il, None);
            }
        }
    }
    // beyond STBI_MAX_DIMENSIONS and zero dimensions
    for (w, h) in [
        (1u32 << 24, 1u32),
        ((1 << 24) + 1, 1),
        (1, (1 << 24) + 1),
        (0, 5),
        (5, 0),
        (u32::MAX, 1),
        (1 << 31, 1 << 31),
    ] {
        push_png(&mut v, rng, w, h, 8, 2, 0, None);
    }
    // IDAT chunk length at the 1<<30 limit (data absent: "outofdata" vs "IDAT size limit")
    for len in [
        (1u64 << 30) - 1,
        1 << 30,
        (1 << 30) + 1,
        0xffff_ffff,
        0x8000_0000,
        4096,
        4097,
        0,
    ] {
        let mut p = pnggen::SIG.to_vec();
        p.extend(pnggen::chunk(b"IHDR", &pnggen::ihdr(2, 2, 8, 0, 0, 0, 0)));
        p.extend_from_slice(&(len as u32).to_be_bytes());
        p.extend_from_slice(b"IDAT");
        p.extend(pnggen::compress(&[0u8; 10], 6, true));
        for (op, rc) in [(OP_LOAD8, 0i8), (OP_INFO, 0)] {
            let mut r = Request::new(op, p.clone());
            r.req_comp = rc;
            v.push(r);
        }
    }
    v
}

struct Bits {
    out: Vec<u8>,
    acc: u64,
    n: u32,
}
impl Bits {
    fn new() -> Self {
        Bits {
            out: vec![],
            acc: 0,
            n: 0,
        }
    }
    fn put(&mut self, v: u32, bits: u32) {
        self.acc |= (v as u64) << self.n;
        self.n += bits;
        while self.n >= 8 {
            self.out.push(self.acc as u8);
            self.acc >>= 8;
            self.n -= 8;
        }
    }
    /// Huffman codes are packed MSB first.
    fn put_code(&mut self, code: u32, bits: u32) {
        for i in (0..bits).rev() {
            self.put((code >> i) & 1, 1);
        }
    }
    fn align(&mut self) {
        if self.n > 0 {
            self.put(0, 8 - self.n);
        }
    }
    fn finish(mut self) -> Vec<u8> {
        self.align();
        self.out
    }
}

/// A deflate stream mixing stored and fixed-Huffman blocks (so a stored block starts at every bit alignment), and
/// sometimes random dynamic-block headers (over-subscribed / incomplete code-length tables). Returns (stream, decoded length).
pub fn deflate_mixed(rng: &mut Rng) -> (Vec<u8>, usize) {
    let mut b = Bits::new();
    let mut out_len = 0usize;
    let nblocks = 1 + rng.below(5);
    for bi in 0..nblocks {
        let last = bi + 1 == nblocks;
        match rng.below(8) {
            0..=2 => {
                b.put(last as u32, 1);
                b.put(0, 2);
                b.align();
                let len = rng.below(40) as u32;
                b.put(len, 16);
                let nlen = if rng.chance(1, 40) {
                    rng.below(65536) as u32
                } else {
                    !len & 0xffff
                };
                b.put(nlen, 16);
                for _ in 0..len {
                    b.put(rng.byte() as u32, 8);
                }
                out_len += len as usize;
            }
            3..=6 => {
                b.put(last as u32, 1);
                b.put(1, 2);
                for _ in 0..rng.below(20) {
                    if out_len > 0 && rng.chance(1, 6) {
                        // length 3 (code 257) at distance 1
                        b.put_code(1, 7);
                        b.put_code(0, 5);
                        out_len += 3;
                    } else {
                        let c = rng.byte() as u32;
                        if c < 144 {
                            b.put_code(0x30 + c, 8)
                        } else {
                            b.put_code(0x190 + c - 144, 9)
                        }
                        out_len += 1;
                    }
                }
                b.put_code(0, 7); // end of block
            }
            _ => {
                b.put(last as u32, 1);
                b.put(2, 2);
                b.put(rng.below(32) as u32, 5);
                b.put(rng.below(32) as u32, 5);
                let hclen = rng.below(16) as u32;
                b.put(hclen, 4);
                for _ in 0..(hclen + 4) {
                    let l = if rng.chance(1, 2) {
                        0
                    } else {
                        rng.below(8) as u32
                    };
                    b.put(l, 3);
                }
                for _ in 0..rng.below(400) {
                    b.put(rng.below(2) as u32, 1);
                }
            }
        }
    }
    (b.finish(), out_len)
}

pub fn zlib_extra_request(rng: &mut Rng) -> Request {
    let header = rng.chance(1, 2);
    // `initial_size == 0` on an expandable buffer makes the upstream C loop forever (`limit *= 2` on 0; the Rust core
    // deliberately fixes that), so a zero initial size is only sent for streams that decode to nothing.
    let empty_case = rng.chance(1, 6);
    let (mut z, len) = if empty_case {
        let mut b = Bits::new();
        b.put(1, 1);
        if rng.chance(1, 2) {
            b.put(0, 2);
            b.align();
            b.put(0, 16);
            b.put(0xffff, 16);
        } else {
            b.put(1, 2);
            b.put_code(0, 7);
        }
        (b.finish(), 0)
    } else if rng.chance(2, 3) {
        deflate_mixed(rng)
    } else {
        // a valid stream with exact-fit parameters
        let raw: Vec<u8> = (0..rng.below(300)).map(|_| rng.byte() % 7).collect();
        let lv = *rng.pick(&[0u8, 1, 6]);
        (pnggen::compress(&raw, lv, false), raw.len())
    };
    if header {
        let mut h = vec![0x78, 0x9c];
        h.extend(z);
        h.extend_from_slice(&[0, 0, 0, 0]);
        z = h;
    }
    let op = if rng.chance(1, 2) {
        OP_ZLIB
    } else {
        OP_ZLIB_BUF
    };
    let mut r = Request::new(op, z);
    r.aux = match rng.below(5) {
        0 if empty_case || op == OP_ZLIB_BUF => 0,
        1 => len as i32,
        2 => (len as i32 - 1).max(0),
        3 => len as i32 + 1,
        _ => rng.below(400) as i32,
    };
    if op == OP_ZLIB && !empty_case {
        r.aux = r.aux.max(1);
    }
    r.aux2 = header as i32;
    r
}

// ---------------------------------------------------------------- A6f step 1: fixed header vectors

/// `bmp()` of `evidence/stb_image/proposals/a6c_vectors.py`: BITMAPFILEHEADER, the header named by `hsz` and `total`
/// (default `len + 64`) bytes of filler. Every field is already reduced to its width by the caller (`0xffff_ffff`
/// stands for the Python `-1`). `masks` is written only for `hsz` 40/56 (3 masks after BI_BITFIELDS) and 108/124 (4).
#[allow(clippy::too_many_arguments)]
fn bmp(
    hsz: u32,
    bpp: u16,
    comp: u32,
    w: u32,
    h: u32,
    planes: u16,
    offset: u32,
    masks: [u32; 4],
    total: Option<usize>,
) -> Vec<u8> {
    let mut d: Vec<u8> = vec![];
    let u16le = |d: &mut Vec<u8>, x: u16| d.extend_from_slice(&x.to_le_bytes());
    let u32le = |d: &mut Vec<u8>, x: u32| d.extend_from_slice(&x.to_le_bytes());
    d.extend_from_slice(b"BM");
    u32le(&mut d, 0);
    u16le(&mut d, 0);
    u16le(&mut d, 0);
    u32le(&mut d, offset);
    u32le(&mut d, hsz);
    if hsz == 12 {
        u16le(&mut d, w as u16);
        u16le(&mut d, h as u16);
        u16le(&mut d, planes);
        u16le(&mut d, bpp);
    } else {
        u32le(&mut d, w);
        u32le(&mut d, h);
        u16le(&mut d, planes);
        u16le(&mut d, bpp);
        u32le(&mut d, comp);
        for _ in 0..5 {
            u32le(&mut d, 0);
        }
        if hsz == 56 {
            for _ in 0..4 {
                u32le(&mut d, 0);
            }
        }
        if matches!(hsz, 40 | 56) && comp == 3 {
            for m in masks.iter().take(3) {
                u32le(&mut d, *m);
            }
        }
        if matches!(hsz, 108 | 124) {
            for m in masks {
                u32le(&mut d, m);
            }
            u32le(&mut d, 0x7352_4742);
            for _ in 0..12 {
                u32le(&mut d, 0);
            }
            if hsz == 124 {
                for _ in 0..4 {
                    u32le(&mut d, 0);
                }
            }
        }
    }
    let total = total.unwrap_or(d.len() + 64);
    d.extend((0..total - d.len()).map(|i| ((i * 7) & 0xff) as u8));
    d
}

/// `tga()` of `a6c_vectors.py`.
#[allow(clippy::too_many_arguments)]
fn tga(cmt: u8, it: u8, w: u16, h: u16, bpp: u8, cmap_bpp: u8, desc: u8, extra: usize) -> Vec<u8> {
    let mut d = vec![0, cmt, it];
    d.extend_from_slice(&0u16.to_le_bytes());
    d.extend_from_slice(&(if cmt != 0 { 256u16 } else { 0 }).to_le_bytes());
    d.push(cmap_bpp);
    d.extend_from_slice(&0u16.to_le_bytes());
    d.extend_from_slice(&0u16.to_le_bytes());
    d.extend_from_slice(&w.to_le_bytes());
    d.extend_from_slice(&h.to_le_bytes());
    d.push(bpp);
    d.push(desc);
    d.extend((0..extra).map(|i| ((i * 13 + 5) & 0xff) as u8));
    d
}

/// `pic()` of `a6c_vectors.py` up to the packet chain: 4-byte picture opcode, 84 pad bytes, the tag at offset 88, the
/// big-endian dimensions and 8 pad bytes (the packets start at offset 104).
fn pic_header(x: u16, y: u16, pict: bool) -> Vec<u8> {
    let mut d = vec![0x53, 0x80, 0xf6, 0x34];
    d.extend(std::iter::repeat_n(0u8, 84));
    d.extend_from_slice(if pict { b"PICT" } else { b"XXXX" });
    d.extend_from_slice(&x.to_be_bytes());
    d.extend_from_slice(&y.to_be_bytes());
    d.extend(std::iter::repeat_n(0u8, 8));
    d
}

fn pic(x: u16, y: u16, packets: &[(u8, u8, u8, u8)], trailing: usize, pict: bool) -> Vec<u8> {
    let mut d = pic_header(x, y, pict);
    for &(ch, sz, ty, chan) in packets {
        d.extend_from_slice(&[ch, sz, ty, chan]);
    }
    d.extend(std::iter::repeat_n(0u8, trailing));
    d
}

/// The 677-byte `jpeg_dht_stale_fast_ac.jpg` of `proposals/EQUIV_SPOTCHECK.md` section 3 (sha256 ab18a64c...): two
/// DHTs for AC table 0 (`n == 256` then `n == 255`) leave `values[255]` stale while `size[255]` is reset, and the
/// entropy data's first AC index is one of the resulting holes. Kills `jpeg.rs:98:21`.
const J01_JPEG: [u8; 677] = [
    0xff, 0xd8, 0xff, 0xdb, 0x00, 0x43, 0x00, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01,
    0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01,
    0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01,
    0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01,
    0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0xff, 0xc4, 0x00, 0x14, 0x00, 0x01, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0xc4, 0x01,
    0x13, 0x10, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x01, 0xff, 0xc4, 0x01, 0x12, 0x10, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0xc0, 0x00, 0x0b, 0x08, 0x00, 0x08, 0x00, 0x08, 0x01,
    0x01, 0x11, 0x00, 0xff, 0xda, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3f, 0x00, 0x7f, 0x80, 0x00,
    0x00, 0x00, 0x00, 0xff, 0xd9,
];

/// The fixed header vectors of `proposals/a6c_vectors.py` (same builders and names; the C outcome of every one is in
/// `proposals/a6c_vectors_c_oracle.txt`) plus the JPEG kill vector above. Deterministic: no RNG is involved.
pub fn header_fixed_vectors() -> Vec<(&'static str, Vec<u8>)> {
    // `bmp()`'s Python defaults: w = 4, h = 4, planes = 1, offset = 54, masks all-0, `len + 64` bytes of filler.
    let b = |hsz: u32, bpp: u16, comp: u32, offset: u32, masks: [u32; 4], total: Option<usize>| {
        bmp(hsz, bpp, comp, 4, 4, 1, offset, masks, total)
    };
    let mut v: Vec<(&'static str, Vec<u8>)> = Vec::with_capacity(46);
    // BMP: `planes == 1` and a valid header size, the two fields the random generator almost never produces
    v.push(("B01_v3_bpp32_c0", b(40, 32, 0, 54, [0; 4], None)));
    v.push(("B02_v3_bpp24_c0_offset0", b(40, 24, 0, 0, [0; 4], None)));
    v.push(("B03_v3_bpp24_c1_rle", b(40, 24, 1, 54, [0; 4], None)));
    v.push(("B04_v3_bpp24_c3", b(40, 24, 3, 54, [1, 2, 4, 0], None)));
    v.push((
        "B05_v3_bpp16_c3_masks_eq",
        b(40, 16, 3, 54, [0, 0, 0, 0], None),
    ));
    v.push((
        "B06_v3_bpp32_c3_masks_eq",
        b(40, 32, 3, 54, [7, 7, 7, 0], None),
    ));
    v.push((
        "B07_v3_bpp16_c3_masks_565",
        b(40, 16, 3, 54, [0xf800, 0x07e0, 0x001f, 0], None),
    ));
    v.push((
        "B08_v3_bpp16_c3_r_eq_g",
        b(40, 16, 3, 54, [0x7c00, 0x7c00, 0x001f, 0], None),
    ));
    v.push((
        "B09_v3_bpp16_c3_g_eq_b",
        b(40, 16, 3, 54, [0x7c00, 0x001f, 0x001f, 0], None),
    ));
    v.push(("B10_v4_bpp24_c0", b(108, 24, 0, 54, [0; 4], None)));
    v.push(("B11_v5_bpp24_c0", b(124, 24, 0, 54, [0; 4], None)));
    v.push(("B12_v4_bpp32_c0_filema0", b(108, 32, 0, 54, [0; 4], None)));
    v.push((
        "B13_v5_bpp24_c0_len300",
        b(124, 24, 0, 54, [0; 4], Some(300)),
    ));
    v.push((
        "B13b_v4_bpp24_c0_len300",
        b(108, 24, 0, 54, [0; 4], Some(300)),
    ));
    v.push((
        "B14_v4_bpp24_cneg_ma_ff000000",
        b(108, 24, 0xffff_ffff, 54, [0, 0, 0, 0xff00_0000], None),
    ));
    v.push((
        "B14b_v4_bpp24_cneg_ma_00ff0000",
        b(108, 24, 0xffff_ffff, 54, [0, 0, 0, 0x00ff_0000], None),
    ));
    v.push(("B15_os2_hsz12_bpp24", b(12, 24, 0, 54, [0; 4], None)));
    v.push(("B16_v3_offset_neg", b(40, 24, 0, 0xffff_ffff, [0; 4], None)));
    v.push(("B17_v2_hsz56_bpp32_c0", b(56, 32, 0, 54, [0; 4], None)));
    v.push(("B18_v3_bpp16_c0", b(40, 16, 0, 54, [0; 4], None)));
    // TGA: dimension 1, and colormapped images with a valid palette entry size
    v.push(("T01_rgb24_w1", tga(0, 2, 1, 5, 24, 0, 0, 64)));
    v.push(("T02_rgb24_h1", tga(0, 2, 5, 1, 24, 0, 0, 64)));
    v.push(("T03_grey8_1x1", tga(0, 3, 1, 1, 8, 0, 0, 64)));
    v.push(("T04_cmap_pal24_idx8", tga(1, 1, 4, 4, 8, 24, 0, 64)));
    v.push(("T05_cmap_pal24_idx16", tga(1, 9, 4, 4, 16, 24, 0, 64)));
    v.push(("T06_cmap_pal24_idx24", tga(1, 1, 4, 4, 24, 24, 0, 64)));
    v.push(("T07_cmap_pal15_idx8", tga(1, 1, 4, 4, 8, 15, 0, 64)));
    // PIC: the "PICT" tag at offset 88, a well-formed packet chain, and dims around the (1 << 28) / x boundary
    v.push(("P01_rgba", pic(8, 8, &[(0, 8, 0, 0xf0)], 16, true)));
    v.push(("P02_rgb", pic(8, 8, &[(0, 8, 0, 0xe0)], 16, true)));
    v.push(("P03_alpha_only", pic(8, 8, &[(0, 8, 0, 0x10)], 16, true)));
    v.push((
        "P04_dims_65535x4096",
        pic(65535, 4096, &[(0, 8, 0, 0xe0)], 16, true),
    ));
    v.push((
        "P04b_dims_4097x65520",
        pic(4097, 65520, &[(0, 8, 0, 0xe0)], 16, true),
    ));
    let chained = |n: usize| {
        let mut p = vec![(1u8, 8u8, 0u8, 0x80u8); n];
        p.push((0, 8, 0, 0x70));
        p
    };
    v.push(("P05_10_chained_then_end", pic(8, 8, &chained(10), 16, true)));
    v.push(("P06_9_chained_then_end", pic(8, 8, &chained(9), 16, true)));
    v.push(("P07_no_PICT_tag", pic(8, 8, &[(0, 8, 0, 0xf0)], 16, false)));
    // HDR: a header line around the 1023-byte token limit, and whitespace before the resolution numbers
    let r = b"#?RADIANCE\n";
    let f = b"FORMAT=32-bit_rle_rgbe\n";
    let h01 = |n: usize| {
        let mut d = r.to_vec();
        d.extend(std::iter::repeat_n(b'x', n));
        d.push(b'\n');
        d.extend_from_slice(f);
        d.extend_from_slice(b"\n-Y 3 +X 4\n");
        d.extend(std::iter::repeat_n(0u8, 8));
        d
    };
    v.push(("H01_line1021_then_format", h01(1021)));
    v.push(("H01_line1022_then_format", h01(1022)));
    v.push(("H01_line1023_then_format", h01(1023)));
    v.push(("H01_line1024_then_format", h01(1024)));
    v.push(("H01_line1025_then_format", h01(1025)));
    let h02 = {
        let mut d = r.to_vec();
        d.extend(std::iter::repeat_n(b'x', 1023));
        d.extend_from_slice(f);
        d.extend_from_slice(b"\n-Y 3 +X 4\n");
        d.extend(std::iter::repeat_n(0u8, 8));
        d
    };
    v.push(("H02_line1023_format_suffix", h02));
    let hres = |mid: &[u8]| {
        let mut d = r.to_vec();
        d.extend_from_slice(f);
        d.extend_from_slice(mid);
        d.extend(std::iter::repeat_n(0u8, 8));
        d
    };
    v.push(("H03_y_two_spaces", hres(b"\n-Y  3 +X 4\n")));
    v.push(("H04_x_tab", hres(b"\n-Y 3 +X \t4\n")));
    v.push(("H05_y_vt_ff_cr", hres(b"\n-Y \x0b\x0c\r3 +X 4\n")));
    v.push(("H06_signs", hres(b"\n-Y +3 +X -4\n")));
    v.push(("J01_dht_stale_fast_ac", J01_JPEG.to_vec()));
    v
}

/// Header-only inputs for every family (plus byte flips / truncations): `info`, `is_16_bit`, `is_hdr` are implemented
/// for all families in the core, so they are compared against C for all of them.
pub fn header_input(rng: &mut Rng) -> Vec<u8> {
    let mut v: Vec<u8> = vec![];
    let be16 = |v: &mut Vec<u8>, x: u32| v.extend_from_slice(&(x as u16).to_be_bytes());
    match rng.below(12) {
        0 => {
            v.extend_from_slice(if rng.chance(1, 2) {
                b"#?RADIANCE\n"
            } else {
                b"#?RGBE\n"
            });
            if rng.chance(3, 4) {
                v.extend_from_slice(b"FORMAT=32-bit_rle_rgbe\n");
            }
            v.push(b'\n');
            let (a, b) = (
                if rng.chance(1, 4) { "+Y" } else { "-Y" },
                if rng.chance(1, 4) { "-X" } else { "+X" },
            );
            v.extend_from_slice(
                format!("{a} {} {b} {}\n", rng.below(70000), rng.below(70000)).as_bytes(),
            );
            v.extend((0..rng.below(20)).map(|_| rng.byte()));
        }
        1 => {
            v.extend_from_slice(if rng.chance(1, 2) {
                b"GIF89a"
            } else {
                b"GIF87a"
            });
            v.extend_from_slice(&(rng.below(70000) as u16).to_le_bytes());
            v.extend_from_slice(&(rng.below(70000) as u16).to_le_bytes());
            v.extend((0..rng.below(30)).map(|_| rng.byte()));
        }
        2 => {
            v.extend_from_slice(b"8BPS");
            be16(
                &mut v,
                if rng.chance(9, 10) {
                    1
                } else {
                    rng.below(4) as u32
                },
            );
            v.extend_from_slice(&[0; 6]);
            be16(&mut v, rng.below(60) as u32);
            v.extend_from_slice(&(rng.below(1 << 20) as u32).to_be_bytes());
            v.extend_from_slice(&(rng.below(1 << 20) as u32).to_be_bytes());
            be16(&mut v, *rng.pick(&[1u32, 8, 16, 32, 0, 24]));
            be16(&mut v, rng.below(5) as u32);
            v.extend((0..rng.below(30)).map(|_| rng.byte()));
        }
        3 => {
            v.extend_from_slice(&[0x53, 0x80, 0xF6, 0x34]);
            v.extend((0..rng.below(120)).map(|_| if rng.chance(1, 3) { 0 } else { rng.byte() }));
        }
        4 => {
            let mut h = [0u8; 18];
            for b in h.iter_mut() {
                *b = if rng.chance(1, 2) { 0 } else { rng.byte() };
            }
            h[1] = rng.below(3) as u8;
            h[2] = *rng.pick(&[1u8, 2, 3, 9, 10, 11, 0, 5]);
            h[16] = *rng.pick(&[8u8, 15, 16, 24, 32, 1, 0]);
            v.extend_from_slice(&h);
            v.extend((0..rng.below(40)).map(|_| rng.byte()));
        }
        5 => {
            v.extend_from_slice(b"BM");
            v.extend((0..rng.below(100)).map(|_| if rng.chance(1, 3) { 0 } else { rng.byte() }));
            if v.len() > 14 && rng.chance(3, 4) {
                v[14] = *rng.pick(&[12u8, 40, 56, 108, 124, 0, 16, 64]);
            }
        }
        6 => {
            let t = *rng.pick(&[b"P1", b"P2", b"P3", b"P4", b"P5", b"P6", b"P7"]);
            v.extend_from_slice(t);
            v.extend_from_slice(
                format!(
                    "\n# c\n{} {}\n{}\n",
                    rng.below(70000),
                    rng.below(70000),
                    *rng.pick(&[1u32, 255, 256, 65535, 65536, 0])
                )
                .as_bytes(),
            );
            v.extend((0..rng.below(20)).map(|_| rng.byte()));
        }
        8 => {
            // BMP: `planes == 1` always, and hsz / bpp / compression / masks / offset from the boundary sets
            let hsz = *rng.pick(&[12u32, 40, 56, 108, 124]);
            let bpp = *rng.pick(&[1u16, 4, 8, 16, 24, 32, 0, 15]);
            let comp = *rng.pick(&[0u32, 0, 1, 2, 3, 3, 4, 5, 0xffff_ffff, 0x8000_0000]);
            let offset = *rng.pick(&[54u32, 0, 0xffff_ffff, 0x7fff_ffff, 138]);
            let m = rng.below(5); // mask shape
            let pick_mask = |rng: &mut Rng| {
                *rng.pick(&[
                    0u32,
                    0xf800,
                    0x07e0,
                    0x001f,
                    0x7c00,
                    0x00ff_0000,
                    0xff00_0000,
                    0xff,
                ])
            };
            let mr = pick_mask(rng);
            let (mut mg, mut mb) = (pick_mask(rng), pick_mask(rng));
            match m {
                0 => {
                    mg = mr;
                    mb = mr;
                }
                1 => mg = mr,
                2 => mb = mg,
                _ => {}
            }
            let ma = *rng.pick(&[0u32, 0xff00_0000, 0x00ff_0000, 1]);
            v = bmp(
                hsz,
                bpp,
                comp,
                rng.below(70000) as u32,
                rng.below(70000) as u32,
                1,
                offset,
                [mr, mg, mb, ma],
                None,
            );
            // > 128 total bytes makes the V4/V5 tail consumption visible in MODE_CB
            let pad = *rng.pick(&[0usize, 8, 64, 200]);
            v.extend((0..pad).map(|_| rng.byte()));
        }
        9 => {
            // TGA: dimensions from {0, 1, 2, random}; colormapped half the time with a valid palette entry size
            let cm = rng.chance(1, 2) as u8;
            let it = if cm == 1 {
                *rng.pick(&[1u8, 9, 2])
            } else {
                *rng.pick(&[2u8, 3, 10, 11, 1])
            };
            let pal = *rng.pick(&[8u8, 15, 16, 24, 32, 0, 7]);
            let bpp = *rng.pick(&[8u8, 16, 15, 24, 32, 0, 12]);
            let dim = |rng: &mut Rng| -> u16 {
                let r = rng.below(65536) as u16;
                *rng.pick(&[0u16, 1, 1, 2, r])
            };
            v = tga(cm, it, dim(rng), dim(rng), bpp, pal, 0, 0);
            v.extend((0..rng.below(40)).map(|_| rng.byte()));
        }
        10 => {
            // PIC: the "PICT" tag, dims around the (1 << 28) / x boundary, a 1..=12 packet chain with size 8
            let xr = rng.below(65536) as u16;
            let x = *rng.pick(&[0u16, 1, 8, 4097, 65535, xr]);
            let y = if x != 0 && rng.chance(1, 2) {
                ((1u32 << 28) / x as u32 + rng.below(3) as u32 - 1).min(65535) as u16
            } else {
                rng.below(65536) as u16
            };
            let pict = rng.chance(3, 4);
            v = pic_header(x, y, pict);
            let n = 1 + rng.below(12) as usize;
            for k in 0..n {
                let chained = (k + 1 < n) as u8;
                let size = if rng.chance(9, 10) { 8u8 } else { rng.byte() };
                let channel = *rng.pick(&[0x10u8, 0x80, 0x40, 0x20, 0xe0, 0xf0, 0]);
                v.extend_from_slice(&[chained, size, 0, channel]);
            }
            // 0 trailing bytes exercises the at_eof failure
            v.extend((0..rng.below(3) * 8).map(|_| 0u8));
        }
        11 => {
            // HDR: header line lengths around the 1023-byte token limit, whitespace variants before the numbers
            v.extend_from_slice(b"#?RADIANCE\n");
            if rng.chance(1, 2) {
                let n = 1020 + rng.below(7) as usize; // 1020..=1026
                v.extend(std::iter::repeat_n(b'x', n));
                if rng.chance(1, 3) {
                    v.extend_from_slice(b"FORMAT=32-bit_rle_rgbe"); // overflow remainder
                }
                v.push(b'\n');
            }
            if rng.chance(4, 5) {
                v.extend_from_slice(b"FORMAT=32-bit_rle_rgbe\n");
            }
            v.push(b'\n');
            // whitespace variants accepted before the resolution numbers
            const WS: [&[u8]; 6] = [b" ", b"  ", b" \t", b" \x0b\x0c\r", b" +", b" -"];
            let ws = |rng: &mut Rng| *rng.pick(&WS);
            v.extend_from_slice(b"-Y");
            v.extend_from_slice(ws(rng));
            let y = rng.below(70000);
            v.extend_from_slice(y.to_string().as_bytes());
            v.extend_from_slice(b" +X");
            v.extend_from_slice(ws(rng));
            let x = rng.below(70000);
            v.extend_from_slice(x.to_string().as_bytes());
            v.push(b'\n');
        }
        _ => {
            v.extend_from_slice(&[0xFF, 0xD8, 0xFF]);
            v.extend((0..rng.below(60)).map(|_| rng.byte()));
        }
    }
    for _ in 0..rng.below(3) {
        if v.is_empty() {
            break;
        }
        match rng.below(3) {
            0 => {
                let k = rng.below(v.len() as u64) as usize;
                v[k] ^= 1 << rng.below(8);
            }
            1 => v.truncate(rng.below(v.len() as u64 + 1) as usize),
            _ => {
                let k = rng.below(v.len() as u64) as usize;
                v[k] = rng.byte();
            }
        }
    }
    v
}

pub fn header_request(rng: &mut Rng) -> Request {
    let data = header_input(rng);
    let op = *rng.pick(&[OP_INFO, OP_INFO, OP_IS16, OP_ISHDR, OP_ISHDR]);
    let mut r = Request::new(op, data);
    r.mode = if rng.chance(1, 3) { MODE_CB } else { MODE_MEM };
    if r.mode == MODE_CB {
        r.sched = crate::cases::random_sched(rng);
    }
    r
}
