//! PNG generator (all colour types / depths / interlace / filters / chunk layouts) and structure-aware mutators.

use crate::rng::Rng;
use miniz_oxide::deflate::{compress_to_vec, compress_to_vec_zlib};

pub fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (n, t) in table.iter_mut().enumerate() {
        let mut c = n as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xedb88320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        *t = c;
    }
    let mut c = 0xffffffffu32;
    for &b in data {
        c = table[((c ^ b as u32) & 0xff) as usize] ^ (c >> 8);
    }
    c ^ 0xffffffff
}

pub const SIG: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];

pub fn chunk(ty: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(data.len() + 12);
    v.extend_from_slice(&(data.len() as u32).to_be_bytes());
    v.extend_from_slice(ty);
    v.extend_from_slice(data);
    let mut c = ty.to_vec();
    c.extend_from_slice(data);
    v.extend_from_slice(&crc32(&c).to_be_bytes());
    v
}

pub fn channels(color: u8) -> usize {
    match color {
        0 | 3 => 1,
        2 => 3,
        4 => 2,
        6 => 4,
        _ => 1,
    }
}

#[derive(Clone, Debug)]
pub struct PngSpec {
    pub w: u32,
    pub h: u32,
    pub color: u8,
    pub depth: u8,
    pub interlace: bool,
    /// 0..=4 fixed filter for every row, 5 = random per row
    pub filter: u8,
    pub palette_n: usize,
    pub oob_index: bool,
    pub trns: bool,
    pub idat_chunks: usize,
    pub level: u8,
    pub iphone: bool,
    pub style: u8,
    pub extra_chunks: usize,
}

pub fn valid_depths(color: u8) -> &'static [u8] {
    match color {
        0 => &[1, 2, 4, 8, 16],
        2 | 4 | 6 => &[8, 16],
        3 => &[1, 2, 4, 8],
        _ => &[8],
    }
}

pub fn random_spec(rng: &mut Rng, max_dim: u32) -> PngSpec {
    let color = *rng.pick(&[0u8, 2, 3, 4, 6]);
    let depth = *rng.pick(valid_depths(color));
    let dim = |rng: &mut Rng| -> u32 {
        match rng.below(10) {
            0 => 1,
            1 => 2,
            2 => 1 + rng.below(9) as u32,
            _ => 1 + rng.below(max_dim as u64) as u32,
        }
    };
    PngSpec {
        w: dim(rng),
        h: dim(rng),
        color,
        depth,
        interlace: rng.chance(1, 3),
        filter: if rng.chance(1, 2) {
            5
        } else {
            rng.below(5) as u8
        },
        palette_n: 1 + rng.below(1 << depth.min(8)) as usize,
        oob_index: rng.chance(1, 8),
        trns: rng.chance(1, 4),
        idat_chunks: 1 + rng.below(3) as usize,
        level: *rng.pick(&[0u8, 1, 3, 6, 9, 10]),
        iphone: color >= 2 && depth == 8 && rng.chance(1, 8),
        style: rng.below(4) as u8,
        extra_chunks: rng.below(3) as usize,
    }
}

fn gen_samples(rng: &mut Rng, w: usize, h: usize, ch: usize, depth: u8, style: u8) -> Vec<u16> {
    let maxv = (1u32 << depth) - 1;
    let mut v = Vec::with_capacity(w * h * ch);
    let base: Vec<u32> = (0..ch).map(|_| rng.below(maxv as u64 + 1) as u32).collect();
    for y in 0..h {
        for x in 0..w {
            for (c, &base_c) in base.iter().enumerate() {
                let s = match style {
                    0 => rng.below(maxv as u64 + 1) as u32, // noise
                    1 => (base_c + (x * 3 + y * 5 + c * 7) as u32) % (maxv + 1), // gradient
                    2 => base_c,                            // flat
                    _ => {
                        if rng.chance(1, 8) {
                            rng.below(maxv as u64 + 1) as u32
                        } else {
                            (base_c + ((x / 3 + y / 3) as u32 & 3)) % (maxv + 1)
                        }
                    }
                };
                v.push(s as u16);
            }
        }
    }
    v
}

fn pack_row(samples: &[u16], depth: u8) -> Vec<u8> {
    match depth {
        16 => samples.iter().flat_map(|s| s.to_be_bytes()).collect(),
        8 => samples.iter().map(|&s| s as u8).collect(),
        d => {
            let per = 8 / d as usize;
            let mut out = vec![0u8; samples.len().div_ceil(per)];
            for (i, &s) in samples.iter().enumerate() {
                let shift = 8 - d as usize * (i % per + 1);
                out[i / per] |= (s as u8) << shift;
            }
            out
        }
    }
}

fn paeth_ref(a: i32, b: i32, c: i32) -> i32 {
    let p = a + b - c;
    let (pa, pb, pc) = ((p - a).abs(), (p - b).abs(), (p - c).abs());
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

pub fn filter_row(ft: u8, row: &[u8], prior: &[u8], bpp: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(row.len() + 1);
    out.push(ft);
    for i in 0..row.len() {
        let a = if i >= bpp { row[i - bpp] as i32 } else { 0 };
        let b = prior[i] as i32;
        let c = if i >= bpp { prior[i - bpp] as i32 } else { 0 };
        let x = row[i] as i32;
        let f = match ft {
            0 => x,
            1 => x - a,
            2 => x - b,
            3 => x - ((a + b) >> 1),
            _ => x - paeth_ref(a, b, c),
        };
        out.push(f as u8);
    }
    out
}

const XORIG: [usize; 7] = [0, 4, 0, 2, 0, 1, 0];
const YORIG: [usize; 7] = [0, 0, 4, 0, 2, 0, 1];
const XSPC: [usize; 7] = [8, 8, 4, 4, 2, 2, 1];
const YSPC: [usize; 7] = [8, 8, 8, 4, 4, 2, 2];

/// Filtered raw image data (what goes into zlib).
pub fn raw_data(rng: &mut Rng, spec: &PngSpec, samples: &[u16]) -> Vec<u8> {
    let (w, h, ch) = (spec.w as usize, spec.h as usize, channels(spec.color));
    let bpp = (ch * spec.depth as usize).div_ceil(8).max(1);
    let mut out = vec![];
    let mut emit = |rng: &mut Rng, rows: Vec<Vec<u8>>| {
        let mut prior = vec![0u8; rows.first().map(|r| r.len()).unwrap_or(0)];
        for r in rows {
            let ft = if spec.filter == 5 {
                rng.below(5) as u8
            } else {
                spec.filter
            };
            out.extend(filter_row(ft, &r, &prior, bpp));
            prior = r;
        }
    };
    if !spec.interlace {
        let rows = (0..h)
            .map(|y| pack_row(&samples[y * w * ch..(y + 1) * w * ch], spec.depth))
            .collect();
        emit(rng, rows);
    } else {
        for p in 0..7 {
            let pw = if w > XORIG[p] {
                (w - XORIG[p]).div_ceil(XSPC[p])
            } else {
                0
            };
            let ph = if h > YORIG[p] {
                (h - YORIG[p]).div_ceil(YSPC[p])
            } else {
                0
            };
            if pw == 0 || ph == 0 {
                continue;
            }
            let mut rows = vec![];
            for j in 0..ph {
                let y = YORIG[p] + j * YSPC[p];
                let mut rs = Vec::with_capacity(pw * ch);
                for i in 0..pw {
                    let x = XORIG[p] + i * XSPC[p];
                    rs.extend_from_slice(&samples[(y * w + x) * ch..(y * w + x + 1) * ch]);
                }
                rows.push(pack_row(&rs, spec.depth));
            }
            emit(rng, rows);
        }
    }
    out
}

pub fn ihdr(w: u32, h: u32, depth: u8, color: u8, comp: u8, filt: u8, interlace: u8) -> Vec<u8> {
    let mut d = vec![];
    d.extend_from_slice(&w.to_be_bytes());
    d.extend_from_slice(&h.to_be_bytes());
    d.extend_from_slice(&[depth, color, comp, filt, interlace]);
    d
}

pub fn compress(raw: &[u8], level: u8, zlib_header: bool) -> Vec<u8> {
    if zlib_header {
        compress_to_vec_zlib(raw, level)
    } else {
        compress_to_vec(raw, level)
    }
}

pub fn build(rng: &mut Rng, spec: &PngSpec) -> Vec<u8> {
    let ch = channels(spec.color);
    let (w, h) = (spec.w as usize, spec.h as usize);
    let mut samples = gen_samples(rng, w, h, ch, spec.depth, spec.style);
    if spec.color == 3 && !spec.oob_index {
        for s in samples.iter_mut() {
            *s %= spec.palette_n as u16;
        }
    }
    let raw = raw_data(rng, spec, &samples);
    let z = compress(&raw, spec.level, !spec.iphone);
    let mut out = SIG.to_vec();
    if spec.iphone {
        out.extend(chunk(b"CgBI", &[0, 0, 0, 0]));
    }
    out.extend(chunk(
        b"IHDR",
        &ihdr(
            spec.w,
            spec.h,
            spec.depth,
            spec.color,
            0,
            0,
            spec.interlace as u8,
        ),
    ));
    for _ in 0..spec.extra_chunks {
        let ty = *rng.pick(&[*b"tEXt", *b"gAMA", *b"pHYs", *b"abCd", *b"sRGB"]);
        let len = rng.below(20) as usize;
        let d: Vec<u8> = (0..len).map(|_| rng.byte()).collect();
        out.extend(chunk(&ty, &d));
    }
    if spec.color == 3 {
        let pal: Vec<u8> = (0..spec.palette_n * 3).map(|_| rng.byte()).collect();
        out.extend(chunk(b"PLTE", &pal));
        if spec.trns {
            let n = 1 + rng.below(spec.palette_n as u64) as usize;
            let t: Vec<u8> = (0..n).map(|_| rng.byte()).collect();
            out.extend(chunk(b"tRNS", &t));
        }
    } else if spec.color == 2 || spec.color == 6 {
        if spec.color == 6 && rng.chance(1, 3) {
            let pal: Vec<u8> = (0..(1 + rng.below(8) as usize) * 3)
                .map(|_| rng.byte())
                .collect();
            out.extend(chunk(b"PLTE", &pal)); // suggested palette on truecolour
        }
        if spec.trns && spec.color == 2 {
            let mut t = vec![];
            let maxv = (1u32 << spec.depth) - 1;
            for &first in samples.iter().take(3) {
                // pick a colour likely to occur: the first pixel
                let v = if rng.chance(1, 2) {
                    first as u32
                } else {
                    rng.below(maxv as u64 + 1) as u32
                };
                t.extend_from_slice(&(v as u16).to_be_bytes());
            }
            out.extend(chunk(b"tRNS", &t));
        }
    } else if spec.color == 0 && spec.trns {
        let maxv = (1u32 << spec.depth) - 1;
        let v = if rng.chance(1, 2) {
            samples[0] as u32
        } else {
            rng.below(maxv as u64 + 1) as u32
        };
        out.extend(chunk(b"tRNS", &(v as u16).to_be_bytes()));
    }
    // split into IDATs
    let n = spec.idat_chunks.max(1);
    let mut pos = 0;
    for i in 0..n {
        let remaining = z.len() - pos;
        let take = if i + 1 == n {
            remaining
        } else {
            rng.below(remaining as u64 + 1) as usize
        };
        out.extend(chunk(b"IDAT", &z[pos..pos + take]));
        pos += take;
    }
    out.extend(chunk(b"IEND", &[]));
    out
}

// ---------------------------------------------------------------------------------------------
// mutation

#[derive(Clone, Debug)]
pub struct Chunk {
    pub ty: [u8; 4],
    pub data: Vec<u8>,
}

/// Tolerant chunk parser (stops at the first structural problem). Returns chunks and trailing bytes.
pub fn parse_chunks(d: &[u8]) -> (Vec<Chunk>, Vec<u8>) {
    let mut v = vec![];
    let mut p = if d.len() >= 8 {
        8
    } else {
        return (v, d.to_vec());
    };
    while p + 8 <= d.len() {
        let len = u32::from_be_bytes(d[p..p + 4].try_into().unwrap()) as usize;
        let ty: [u8; 4] = d[p + 4..p + 8].try_into().unwrap();
        if p + 8 + len > d.len() {
            break;
        }
        v.push(Chunk {
            ty,
            data: d[p + 8..p + 8 + len].to_vec(),
        });
        p += 8 + len + 4;
        if p > d.len() {
            p = d.len();
            break;
        }
    }
    (v, d[p.min(d.len())..].to_vec())
}

pub fn assemble(chunks: &[Chunk], rng: &mut Rng, bad_crc_pct: u64) -> Vec<u8> {
    let mut out = SIG.to_vec();
    for c in chunks {
        let mut ch = chunk(&c.ty, &c.data);
        if rng.chance(bad_crc_pct, 100) {
            let n = ch.len();
            ch[n - 1] ^= 0x5a;
        }
        out.extend(ch);
    }
    out
}

const BOUNDARY_DIMS: [u32; 18] = [
    0,
    1,
    2,
    3,
    7,
    8,
    9,
    15,
    16,
    17,
    255,
    256,
    65535,
    65536,
    1 << 24,
    (1 << 24) + 1,
    1 << 30,
    u32::MAX,
];

fn boundary_dim(rng: &mut Rng) -> u32 {
    if rng.chance(1, 4) {
        // sizes whose products sit near the 2^30 / INT_MAX limits
        *rng.pick(&[16384u32, 32768, 23170, 46341, 65535, 1 << 20, 1 << 15])
    } else {
        *rng.pick(&BOUNDARY_DIMS)
    }
}

/// One structure-aware mutation of a PNG file.
pub fn mutate_png(rng: &mut Rng, src: &[u8], max_pixels: u64) -> Vec<u8> {
    let (mut chunks, trailing) = parse_chunks(src);
    if chunks.is_empty() {
        return mutate_bytes(rng, src);
    }
    let nm = 1 + rng.below(3);
    for _ in 0..nm {
        if chunks.is_empty() {
            break; // a previous mutation removed everything
        }
        match rng.below(16) {
            0 | 1 => {
                // IHDR field boundary values
                if let Some(c) = chunks.iter_mut().find(|c| &c.ty == b"IHDR") {
                    if c.data.len() < 13 {
                        c.data.resize(13, 0);
                    }
                    match rng.below(7) {
                        0 => c.data[0..4].copy_from_slice(&boundary_dim(rng).to_be_bytes()),
                        1 => c.data[4..8].copy_from_slice(&boundary_dim(rng).to_be_bytes()),
                        2 => c.data[8] = *rng.pick(&[0u8, 1, 2, 3, 4, 8, 15, 16, 17, 32, 255]),
                        3 => c.data[9] = *rng.pick(&[0u8, 1, 2, 3, 4, 5, 6, 7, 8, 255]),
                        4 => c.data[10] = rng.byte() & 3,
                        5 => c.data[11] = rng.byte() & 3,
                        _ => c.data[12] = *rng.pick(&[0u8, 1, 2, 255]),
                    }
                }
            }
            2 => {
                // change IHDR length
                if let Some(c) = chunks.iter_mut().find(|c| &c.ty == b"IHDR") {
                    let n = *rng.pick(&[0usize, 1, 12, 14, 20]);
                    c.data.resize(n, 0);
                }
            }
            3 => {
                if chunks.len() > 1 {
                    let i = rng.below(chunks.len() as u64) as usize;
                    chunks.remove(i);
                }
            }
            4 => {
                let i = rng.below(chunks.len() as u64) as usize;
                let c = chunks[i].clone();
                chunks.insert(i, c);
            }
            5 => {
                if chunks.len() > 1 {
                    let (i, j) = (
                        rng.below(chunks.len() as u64) as usize,
                        rng.below(chunks.len() as u64) as usize,
                    );
                    chunks.swap(i, j);
                }
            }
            6 => {
                // chunk type tweak (case bits flip ancillary/critical, or random type)
                let i = rng.below(chunks.len() as u64) as usize;
                if rng.chance(1, 2) {
                    let b = rng.below(4) as usize;
                    chunks[i].ty[b] ^= 0x20;
                } else {
                    chunks[i].ty = [rng.byte(), rng.byte(), rng.byte(), rng.byte()];
                }
            }
            7 | 8 => {
                // IDAT: decompress, mutate raw filtered data, recompress
                if let Some(i) = chunks.iter().position(|c| &c.ty == b"IDAT") {
                    let all: Vec<u8> = chunks
                        .iter()
                        .filter(|c| &c.ty == b"IDAT")
                        .flat_map(|c| c.data.clone())
                        .collect();
                    let had_header = all.len() > 2 && (all[0] & 15) == 8;
                    let raw = if had_header {
                        miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(&all, 1 << 24)
                    } else {
                        miniz_oxide::inflate::decompress_to_vec_with_limit(&all, 1 << 24)
                    };
                    if let Ok(mut raw) = raw {
                        match rng.below(6) {
                            0 => {
                                // random filter-byte-ish corruption: set many bytes
                                let n = 1 + rng.below(8);
                                for _ in 0..n {
                                    if !raw.is_empty() {
                                        let k = rng.below(raw.len() as u64) as usize;
                                        let rb = rng.byte();
                                        raw[k] = *rng.pick(&[0u8, 1, 2, 3, 4, 5, 7, 255, rb]);
                                    }
                                }
                            }
                            1 => raw.truncate(rng.below(raw.len() as u64 + 1) as usize),
                            2 => raw.extend((0..rng.below(64)).map(|_| rng.byte())),
                            3 => raw.extend(std::iter::repeat_n(0, rng.below(2000) as usize)),
                            4 if !raw.is_empty() => {
                                let k = rng.below(raw.len() as u64) as usize;
                                raw[k] ^= 1 << rng.below(8);
                            }
                            _ => {}
                        }
                        let hdr = if rng.chance(1, 10) {
                            !had_header
                        } else {
                            had_header
                        };
                        let z = compress(&raw, *rng.pick(&[0u8, 1, 6, 9]), hdr);
                        let first = i;
                        chunks.retain(|c| &c.ty != b"IDAT");
                        let at = first.min(chunks.len());
                        let n = 1 + rng.below(3) as usize;
                        let mut pos = 0;
                        for k in 0..n {
                            let take = if k + 1 == n {
                                z.len() - pos
                            } else {
                                rng.below((z.len() - pos) as u64 + 1) as usize
                            };
                            chunks.insert(
                                (at + k).min(chunks.len()),
                                Chunk {
                                    ty: *b"IDAT",
                                    data: z[pos..pos + take].to_vec(),
                                },
                            );
                            pos += take;
                        }
                    }
                }
            }
            9 => {
                // flip bits directly in compressed data
                let idats: Vec<usize> = (0..chunks.len())
                    .filter(|&i| &chunks[i].ty == b"IDAT")
                    .collect();
                if !idats.is_empty() {
                    let i = *rng.pick(&idats);
                    let n = chunks[i].data.len();
                    if n > 0 {
                        for _ in 0..1 + rng.below(3) {
                            let k = rng.below(n as u64) as usize;
                            chunks[i].data[k] ^= 1 << rng.below(8);
                        }
                    }
                }
            }
            10 => {
                // PLTE / tRNS manipulation
                let cands: Vec<usize> = (0..chunks.len())
                    .filter(|&i| matches!(&chunks[i].ty, b"PLTE" | b"tRNS"))
                    .collect();
                if !cands.is_empty() {
                    let i = *rng.pick(&cands);
                    match rng.below(3) {
                        0 => {
                            let n = rng.below(chunks[i].data.len() as u64 + 4) as usize;
                            chunks[i].data.resize(n, rng.byte());
                        }
                        1 => {
                            if !chunks[i].data.is_empty() {
                                let k = rng.below(chunks[i].data.len() as u64) as usize;
                                chunks[i].data[k] = rng.byte();
                            }
                        }
                        _ => chunks[i]
                            .data
                            .extend((0..rng.below(800)).map(|_| rng.byte())),
                    }
                }
            }
            11 => {
                // insert a random chunk
                let ty = *rng.pick(&[
                    *b"tRNS", *b"PLTE", *b"IDAT", *b"IEND", *b"IHDR", *b"CgBI", *b"gAMA", *b"zzzz",
                    *b"ZZZZ",
                ]);
                let d: Vec<u8> = (0..rng.below(40)).map(|_| rng.byte()).collect();
                let i = rng.below(chunks.len() as u64 + 1) as usize;
                chunks.insert(i, Chunk { ty, data: d });
            }
            12 => {
                // truncate the file's chunk list
                let n = rng.below(chunks.len() as u64) as usize;
                chunks.truncate(n.max(1));
            }
            13 => {
                // CgBI toggle (iPhone) -- header-less zlib handling
                if let Some(i) = chunks.iter().position(|c| &c.ty == b"CgBI") {
                    chunks.remove(i);
                } else {
                    chunks.insert(
                        0,
                        Chunk {
                            ty: *b"CgBI",
                            data: vec![0; rng.below(6) as usize],
                        },
                    );
                }
            }
            _ => {
                let i = rng.below(chunks.len() as u64) as usize;
                if !chunks[i].data.is_empty() {
                    let k = rng.below(chunks[i].data.len() as u64) as usize;
                    chunks[i].data[k] ^= 1 << rng.below(8);
                }
            }
        }
    }
    // keep generated sizes tame unless the mutation explicitly chose a boundary dimension
    let _ = max_pixels;
    let mut out = assemble(&chunks, rng, 3);
    match rng.below(10) {
        0 => out.truncate(rng.below(out.len() as u64 + 1) as usize),
        1 => out.extend(trailing),
        2 => out.extend((0..rng.below(32)).map(|_| rng.byte())),
        _ => {}
    }
    out
}

/// Plain byte-level mutation (flip / overwrite / truncate / splice).
pub fn mutate_bytes(rng: &mut Rng, src: &[u8]) -> Vec<u8> {
    let mut d = src.to_vec();
    if d.is_empty() {
        return (0..rng.below(16)).map(|_| rng.byte()).collect();
    }
    for _ in 0..1 + rng.below(4) {
        match rng.below(5) {
            0 => {
                let k = rng.below(d.len() as u64) as usize;
                d[k] ^= 1 << rng.below(8);
            }
            1 => {
                let k = rng.below(d.len() as u64) as usize;
                let rb = rng.byte();
                d[k] = *rng.pick(&[0u8, 1, 0x7f, 0x80, 0xff, rb]);
            }
            2 => d.truncate(rng.below(d.len() as u64 + 1) as usize),
            3 => {
                let k = rng.below(d.len() as u64 + 1) as usize;
                d.insert(k, rng.byte());
            }
            _ => {
                if d.len() > 1 {
                    let k = rng.below(d.len() as u64) as usize;
                    d.remove(k);
                }
            }
        }
        if d.is_empty() {
            break;
        }
    }
    d
}
