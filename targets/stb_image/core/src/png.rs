//! PNG decoder (`stbi__parse_png_file` and friends).

use crate::convert::{convert_format, mad2sizes_valid, mad3sizes_valid, malloc_sized, try_vec};
use crate::ctx::{Ctx, Failed, Reason, Res};
use crate::zlib::zlib_decode_malloc_guesssize_headerflag;
use crate::Samples;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scan {
    Load,
    Type,
    Header,
}

const F_NONE: u8 = 0;
const F_SUB: u8 = 1;
const F_UP: u8 = 2;
const F_AVG: u8 = 3;
const F_PAETH: u8 = 4;
const F_AVG_FIRST: u8 = 5; // synthetic filter used for first scanline

const FIRST_ROW_FILTER: [u8; 5] = [F_NONE, F_SUB, F_NONE, F_AVG_FIRST, F_SUB];

const DEPTH_SCALE_TABLE: [u8; 9] = [0, 0xff, 0x55, 0, 0x11, 0, 0, 0, 0x01];

/// `stbi__paeth` (branch-free formulation; equivalent to the PNG-spec reference, see `tests::paeth_exhaustive`)
#[inline]
pub(crate) fn paeth(a: i32, b: i32, c: i32) -> i32 {
    let thresh = c * 3 - (a + b);
    let lo = if a < b { a } else { b };
    let hi = if a < b { b } else { a };
    let t0 = if hi <= thresh { lo } else { c };
    if thresh <= lo {
        hi
    } else {
        t0
    }
}

/// A zeroed vector of `n` samples that does not touch memory eagerly (calloc-backed), after checking
/// that `n` elements can be allocated at all (the C `malloc` NULL check).
trait ZeroVec: Sized + Copy {
    fn zeroed(n: usize) -> Vec<Self>;
}
impl ZeroVec for u8 {
    fn zeroed(n: usize) -> Vec<u8> {
        vec![0u8; n]
    }
}
impl ZeroVec for u16 {
    fn zeroed(n: usize) -> Vec<u16> {
        vec![0u16; n]
    }
}

/// `stbi__create_png_alpha_expand8` for one row, appending to `out`: img_n 1 or 3, adds an all-255 alpha.
fn alpha_expand8(out: &mut Vec<u8>, src: &[u8], x: usize, img_n: i32) {
    if img_n == 1 {
        for &s in &src[..x] {
            out.push(s);
            out.push(255);
        }
    } else {
        for p in src[..x * 3].chunks_exact(3) {
            out.extend_from_slice(&[p[0], p[1], p[2], 255]);
        }
    }
}

/// `stbi__create_png_image_raw`
#[allow(clippy::too_many_arguments)]
fn create_png_image_raw(
    ctx: &mut Ctx,
    raw: &[u8],
    raw_len: u32,
    out_n: i32,
    x: u32,
    y: u32,
    depth: i32,
    color: i32,
) -> Res<Samples> {
    let bytes: i32 = if depth == 16 { 2 } else { 1 };
    let img_n = ctx.img_n;
    let output_bytes = out_n * bytes;
    let mut filter_bytes = img_n * bytes;
    let mut width = x as i32;

    // a->out = malloc_mad3(x, y, output_bytes, 0)
    let out_alloc_ok = mad3sizes_valid(x as i32, y as i32, output_bytes, 0);
    let out_samples = (x as usize) * (y as usize) * (out_n as usize);
    let mut out8: Vec<u8> = Vec::new();
    let mut out16: Vec<u16> = Vec::new();
    if out_alloc_ok {
        if depth == 16 {
            out16 = try_vec::<u16>(out_samples).unwrap_or_default();
        } else {
            out8 = try_vec::<u8>(out_samples).unwrap_or_default();
        }
    }
    if !out_alloc_ok || (out_samples > 0 && out8.capacity() == 0 && out16.capacity() == 0) {
        return ctx.fail("outofmem");
    }

    if !mad3sizes_valid(img_n, x as i32, depth, 7) {
        return ctx.fail("too large");
    }
    let img_width_bytes: u32 = ((img_n as u32)
        .wrapping_mul(x)
        .wrapping_mul(depth as u32)
        .wrapping_add(7))
        >> 3;
    if !mad2sizes_valid(img_width_bytes as i32, y as i32, img_width_bytes as i32) {
        return ctx.fail("too large");
    }
    let img_len = (img_width_bytes + 1).wrapping_mul(y);
    // extra data after the pixels is tolerated (upstream issue #276): only raw_len < img_len is an error
    if raw_len < img_len {
        return ctx.fail("not enough pixels");
    }
    let iwb = img_width_bytes as usize;
    // two scan lines of filter workspace: stbi__malloc_mad2(img_width_bytes, 2, 0)
    let Some(mut filter_buf) = malloc_sized::<u8>(iwb as i64 * 2) else {
        return ctx.fail("outofmem");
    };
    filter_buf.resize(iwb * 2, 0);

    // filtering for low-bit-depth images
    if depth < 8 {
        filter_bytes = 1;
        width = img_width_bytes as i32;
    }
    let fb = filter_bytes as usize;
    let nk = (width as usize) * fb;
    let xs = x as usize;
    let mut rp = 0usize;

    for j in 0..y {
        let (lo, hi) = filter_buf.split_at_mut(iwb);
        let (cur, prior): (&mut [u8], &mut [u8]) = if j & 1 == 0 { (lo, hi) } else { (hi, lo) };
        let mut filter = raw[rp];
        rp += 1;
        if filter > 4 {
            return ctx.fail("invalid filter");
        }
        // if first row, use special filter that doesn't sample previous row
        if j == 0 {
            filter = FIRST_ROW_FILTER[filter as usize];
        }
        let r = &raw[rp..rp + nk];
        match filter {
            F_NONE => cur[..nk].copy_from_slice(r),
            F_SUB => {
                cur[..fb].copy_from_slice(&r[..fb]);
                for k in fb..nk {
                    cur[k] = r[k].wrapping_add(cur[k - fb]);
                }
            }
            F_UP => {
                for k in 0..nk {
                    cur[k] = r[k].wrapping_add(prior[k]);
                }
            }
            F_AVG => {
                for k in 0..fb {
                    cur[k] = r[k].wrapping_add(prior[k] >> 1);
                }
                for k in fb..nk {
                    cur[k] = r[k].wrapping_add(((prior[k] as u32 + cur[k - fb] as u32) >> 1) as u8);
                }
            }
            F_PAETH => {
                for k in 0..fb {
                    cur[k] = r[k].wrapping_add(prior[k]); // prior[k] == paeth(0, prior[k], 0)
                }
                for k in fb..nk {
                    let p = paeth(cur[k - fb] as i32, prior[k] as i32, prior[k - fb] as i32);
                    cur[k] = r[k].wrapping_add(p as u8);
                }
            }
            _ => {
                // F_AVG_FIRST
                cur[..fb].copy_from_slice(&r[..fb]);
                for k in fb..nk {
                    cur[k] = r[k].wrapping_add(cur[k - fb] >> 1);
                }
            }
        }
        rp += nk;

        // expand decoded bits in cur to the output row, also adding an extra alpha channel if desired
        if depth < 8 {
            let scale: u8 = if color == 0 {
                DEPTH_SCALE_TABLE[depth as usize]
            } else {
                1
            };
            let nsmp = xs * img_n as usize;
            let mut row: Vec<u8> = Vec::with_capacity(nsmp);
            let mut inb: u8 = 0;
            let mut ip = 0usize;
            let (shift_step, mask, top): (u32, usize, u32) = match depth {
                4 => (4, 1, 4),
                2 => (2, 3, 6),
                _ => (1, 7, 7),
            };
            for i in 0..nsmp {
                if i & mask == 0 {
                    inb = cur[ip];
                    ip += 1;
                }
                row.push(scale.wrapping_mul(inb >> top));
                inb <<= shift_step;
            }
            if img_n != out_n {
                alpha_expand8(&mut out8, &row, xs, img_n);
            } else {
                out8.extend_from_slice(&row);
            }
        } else if depth == 8 {
            if img_n == out_n {
                out8.extend_from_slice(&cur[..xs * img_n as usize]);
            } else {
                alpha_expand8(&mut out8, cur, xs, img_n);
            }
        } else {
            // 16: convert from big-endian to native
            let be = |a: u8, b: u8| ((a as u16) << 8) | b as u16;
            if img_n == out_n {
                for p in cur[..xs * img_n as usize * 2].chunks_exact(2) {
                    out16.push(be(p[0], p[1]));
                }
            } else if img_n == 1 {
                for p in cur[..xs * 2].chunks_exact(2) {
                    out16.extend_from_slice(&[be(p[0], p[1]), 0xffff]);
                }
            } else {
                for p in cur[..xs * 6].chunks_exact(6) {
                    out16.extend_from_slice(&[
                        be(p[0], p[1]),
                        be(p[2], p[3]),
                        be(p[4], p[5]),
                        0xffff,
                    ]);
                }
            }
        }
    }
    Ok(if depth == 16 {
        Samples::U16(out16)
    } else {
        Samples::U8(out8)
    })
}

/// `stbi__create_png_image`
fn create_png_image(
    ctx: &mut Ctx,
    image_data: &[u8],
    image_data_len: u32,
    out_n: i32,
    depth: i32,
    color: i32,
    interlaced: bool,
) -> Res<Samples> {
    let bytes: i32 = if depth == 16 { 2 } else { 1 };
    let out_bytes = out_n * bytes;
    if !interlaced {
        return create_png_image_raw(
            ctx,
            image_data,
            image_data_len,
            out_n,
            ctx.img_x,
            ctx.img_y,
            depth,
            color,
        );
    }
    // de-interlacing
    if !mad3sizes_valid(ctx.img_x as i32, ctx.img_y as i32, out_bytes, 0) {
        return ctx.fail("outofmem");
    }
    let total = (ctx.img_x as usize) * (ctx.img_y as usize) * (out_n as usize);
    if try_vec::<u8>(total * bytes as usize).is_none() {
        return ctx.fail("outofmem");
    }
    let mut final8: Vec<u8> = Vec::new();
    let mut final16: Vec<u16> = Vec::new();
    let mut have_final = false;
    const XORIG: [u32; 7] = [0, 4, 0, 2, 0, 1, 0];
    const YORIG: [u32; 7] = [0, 0, 4, 0, 2, 0, 1];
    const XSPC: [u32; 7] = [8, 8, 4, 4, 2, 2, 1];
    const YSPC: [u32; 7] = [8, 8, 8, 4, 4, 2, 2];
    let mut data = image_data;
    let mut data_len = image_data_len;
    for p in 0..7 {
        // pass1_x[4] = 0, pass1_x[5] = 1, pass1_x[12] = 1
        let x = (ctx.img_x.wrapping_sub(XORIG[p]).wrapping_add(XSPC[p] - 1) / XSPC[p]) as i32;
        let y = (ctx.img_y.wrapping_sub(YORIG[p]).wrapping_add(YSPC[p] - 1) / YSPC[p]) as i32;
        if x != 0 && y != 0 {
            let img_len = ((((ctx.img_n.wrapping_mul(x).wrapping_mul(depth)).wrapping_add(7)) >> 3)
                as u32
                + 1)
            .wrapping_mul(y as u32);
            let pass =
                create_png_image_raw(ctx, data, data_len, out_n, x as u32, y as u32, depth, color)?;
            if !have_final {
                // the C buffer is malloc'd up front but only touched as passes are copied in
                if depth == 16 {
                    final16 = <u16 as ZeroVec>::zeroed(total);
                } else {
                    final8 = <u8 as ZeroVec>::zeroed(total);
                }
                have_final = true;
            }
            let (xs, ys, on) = (x as usize, y as usize, out_n as usize);
            let (ix, iy) = (ctx.img_x as usize, ctx.img_y as usize);
            let _ = iy;
            for j in 0..ys {
                for i in 0..xs {
                    let out_y = j * YSPC[p] as usize + YORIG[p] as usize;
                    let out_x = i * XSPC[p] as usize + XORIG[p] as usize;
                    let d = (out_y * ix + out_x) * on;
                    let s = (j * xs + i) * on;
                    match &pass {
                        Samples::U8(v) => final8[d..d + on].copy_from_slice(&v[s..s + on]),
                        Samples::U16(v) => final16[d..d + on].copy_from_slice(&v[s..s + on]),
                    }
                }
            }
            data = &data[(img_len as usize).min(data.len())..];
            data_len = data_len.wrapping_sub(img_len);
        }
    }
    if !have_final {
        // cannot happen for a valid image (pass 0 is never empty); keep the shape of the C code
        if depth == 16 {
            final16 = <u16 as ZeroVec>::zeroed(total);
        } else {
            final8 = <u8 as ZeroVec>::zeroed(total);
        }
    }
    Ok(if depth == 16 {
        Samples::U16(final16)
    } else {
        Samples::U8(final8)
    })
}

/// `stbi__compute_transparency` / `stbi__compute_transparency16`
fn compute_transparency(ctx: &Ctx, out: &mut Samples, tc: [u8; 3], tc16: [u16; 3], out_n: i32) {
    let pixel_count = (ctx.img_x.wrapping_mul(ctx.img_y)) as usize;
    match out {
        Samples::U8(p) => {
            if out_n == 2 {
                for px in p.chunks_exact_mut(2).take(pixel_count) {
                    px[1] = if px[0] == tc[0] { 0 } else { 255 };
                }
            } else {
                for px in p.chunks_exact_mut(4).take(pixel_count) {
                    if px[0] == tc[0] && px[1] == tc[1] && px[2] == tc[2] {
                        px[3] = 0;
                    }
                }
            }
        }
        Samples::U16(p) => {
            if out_n == 2 {
                for px in p.chunks_exact_mut(2).take(pixel_count) {
                    px[1] = if px[0] == tc16[0] { 0 } else { 65535 };
                }
            } else {
                for px in p.chunks_exact_mut(4).take(pixel_count) {
                    if px[0] == tc16[0] && px[1] == tc16[1] && px[2] == tc16[2] {
                        px[3] = 0;
                    }
                }
            }
        }
    }
}

/// `stbi__expand_png_palette`
fn expand_png_palette(
    ctx: &mut Ctx,
    orig: &[u8],
    palette: &[u8; 1024],
    pal_img_n: i32,
) -> Res<Vec<u8>> {
    let pixel_count = ctx.img_x.wrapping_mul(ctx.img_y);
    if !mad2sizes_valid(pixel_count as i32, pal_img_n, 0) {
        return ctx.fail("outofmem");
    }
    let Some(mut p) = try_vec::<u8>(pixel_count as usize * pal_img_n as usize) else {
        return ctx.fail("outofmem");
    };
    for &o in &orig[..pixel_count as usize] {
        let n = o as usize * 4;
        if pal_img_n == 3 {
            p.extend_from_slice(&palette[n..n + 3]);
        } else {
            p.extend_from_slice(&palette[n..n + 4]);
        }
    }
    Ok(p)
}

/// `stbi__de_iphone` on the raw byte view of the output (C reinterprets even 16-bit output as bytes).
fn de_iphone_bytes(p: &mut [u8], pixel_count: usize, out_n: i32, unpremultiply: bool) {
    if out_n == 3 {
        // convert bgr to rgb
        for px in p.chunks_exact_mut(3).take(pixel_count) {
            px.swap(0, 2);
        }
    } else if unpremultiply {
        // convert bgr to rgb and unpremultiply
        for px in p.chunks_exact_mut(4).take(pixel_count) {
            let a = px[3];
            let t = px[0];
            if a != 0 {
                let half = a / 2;
                let (a, half) = (a as i32, half as i32);
                px[0] = ((px[2] as i32 * 255 + half) / a) as u8;
                px[1] = ((px[1] as i32 * 255 + half) / a) as u8;
                px[2] = ((t as i32 * 255 + half) / a) as u8;
            } else {
                px[0] = px[2];
                px[2] = t;
            }
        }
    } else {
        for px in p.chunks_exact_mut(4).take(pixel_count) {
            px.swap(0, 2);
        }
    }
}

fn de_iphone(ctx: &Ctx, out: &mut Samples) {
    let pixel_count = ctx.img_x.wrapping_mul(ctx.img_y) as usize;
    match out {
        Samples::U8(p) => de_iphone_bytes(p, pixel_count, ctx.img_out_n, ctx.cfg.unpremultiply),
        Samples::U16(p) => {
            let mut bytes: Vec<u8> = p.iter().flat_map(|v| v.to_le_bytes()).collect();
            de_iphone_bytes(
                &mut bytes,
                pixel_count,
                ctx.img_out_n,
                ctx.cfg.unpremultiply,
            );
            for (v, b) in p.iter_mut().zip(bytes.chunks_exact(2)) {
                *v = u16::from_le_bytes([b[0], b[1]]);
            }
        }
    }
}

/// `stbi__check_png_header`
fn check_png_header(ctx: &mut Ctx) -> Res<()> {
    const SIG: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];
    for &s in &SIG {
        if ctx.get8() != s {
            return ctx.fail("bad png sig");
        }
    }
    Ok(())
}

const fn png_type(a: u8, b: u8, c: u8, d: u8) -> u32 {
    ((a as u32) << 24) + ((b as u32) << 16) + ((c as u32) << 8) + d as u32
}

pub(crate) struct PngState {
    pub depth: i32,
    pub out: Option<Samples>,
}

/// `stbi__parse_png_file`
fn parse_png_file(ctx: &mut Ctx, z: &mut PngState, scan: Scan, req_comp: i32) -> Res<()> {
    let mut palette = [0u8; 1024]; // C: uninitialised stack; unwritten entries read as 0 here
    let mut pal_img_n: i32 = 0;
    let mut has_trans = false;
    let mut tc = [0u8; 3];
    let mut tc16 = [0u16; 3];
    let mut ioff: u32 = 0;
    let mut idata_limit: u32 = 0;
    let mut pal_len: u32 = 0;
    let mut first = true;
    let mut interlace = 0;
    let mut color = 0;
    let mut is_iphone = false;
    let mut idata: Vec<u8> = Vec::new();

    z.out = None;
    check_png_header(ctx)?;
    if scan == Scan::Type {
        return Ok(());
    }

    loop {
        let c_length = ctx.get32be();
        let c_type = ctx.get32be();
        match c_type {
            t if t == png_type(b'C', b'g', b'B', b'I') => {
                is_iphone = true;
                ctx.skip(c_length as i32);
            }
            t if t == png_type(b'I', b'H', b'D', b'R') => {
                if !first {
                    return ctx.fail("multiple IHDR");
                }
                first = false;
                if c_length != 13 {
                    return ctx.fail("bad IHDR len");
                }
                ctx.img_x = ctx.get32be();
                ctx.img_y = ctx.get32be();
                if ctx.img_y > crate::MAX_DIMENSIONS {
                    return ctx.fail("too large");
                }
                if ctx.img_x > crate::MAX_DIMENSIONS {
                    return ctx.fail("too large");
                }
                z.depth = ctx.get8() as i32;
                if !matches!(z.depth, 1 | 2 | 4 | 8 | 16) {
                    return ctx.fail("1/2/4/8/16-bit only");
                }
                color = ctx.get8() as i32;
                if color > 6 {
                    return ctx.fail("bad ctype");
                }
                if color == 3 && z.depth == 16 {
                    return ctx.fail("bad ctype");
                }
                if color == 3 {
                    pal_img_n = 3;
                } else if color & 1 != 0 {
                    return ctx.fail("bad ctype");
                }
                let comp = ctx.get8();
                if comp != 0 {
                    return ctx.fail("bad comp method");
                }
                let filter = ctx.get8();
                if filter != 0 {
                    return ctx.fail("bad filter method");
                }
                interlace = ctx.get8();
                if interlace > 1 {
                    return ctx.fail("bad interlace method");
                }
                if ctx.img_x == 0 || ctx.img_y == 0 {
                    return ctx.fail("0-pixel image");
                }
                if pal_img_n == 0 {
                    ctx.img_n =
                        (if color & 2 != 0 { 3 } else { 1 }) + (if color & 4 != 0 { 1 } else { 0 });
                    if (1u32 << 30) / ctx.img_x / (ctx.img_n as u32) < ctx.img_y {
                        return ctx.fail("too large");
                    }
                } else {
                    // if paletted, then pal_n is our final components, and img_n is # components to decompress/filter.
                    ctx.img_n = 1;
                    if (1u32 << 30) / ctx.img_x / 4 < ctx.img_y {
                        return ctx.fail("too large");
                    }
                }
                // even with SCAN_header, have to scan to see if we have a tRNS
            }
            t if t == png_type(b'P', b'L', b'T', b'E') => {
                if first {
                    return ctx.fail("first not IHDR");
                }
                if c_length > 256 * 3 {
                    return ctx.fail("invalid PLTE");
                }
                pal_len = c_length / 3;
                if pal_len * 3 != c_length {
                    return ctx.fail("invalid PLTE");
                }
                for i in 0..pal_len as usize {
                    palette[i * 4] = ctx.get8();
                    palette[i * 4 + 1] = ctx.get8();
                    palette[i * 4 + 2] = ctx.get8();
                    palette[i * 4 + 3] = 255;
                }
            }
            t if t == png_type(b't', b'R', b'N', b'S') => {
                if first {
                    return ctx.fail("first not IHDR");
                }
                if idata_limit != 0 {
                    return ctx.fail("tRNS after IDAT");
                }
                if pal_img_n != 0 {
                    if scan == Scan::Header {
                        ctx.img_n = 4;
                        return Ok(());
                    }
                    if pal_len == 0 {
                        return ctx.fail("tRNS before PLTE");
                    }
                    if c_length > pal_len {
                        return ctx.fail("bad tRNS len");
                    }
                    pal_img_n = 4;
                    for i in 0..c_length as usize {
                        palette[i * 4 + 3] = ctx.get8();
                    }
                } else {
                    if ctx.img_n & 1 == 0 {
                        return ctx.fail("tRNS with alpha");
                    }
                    if c_length != (ctx.img_n as u32) * 2 {
                        return ctx.fail("bad tRNS len");
                    }
                    has_trans = true;
                    // non-paletted with tRNS = constant alpha. if header-scanning, we can stop now.
                    if scan == Scan::Header {
                        ctx.img_n += 1;
                        return Ok(());
                    }
                    if z.depth == 16 {
                        for t in tc16.iter_mut().take(ctx.img_n.min(3) as usize) {
                            *t = ctx.get16be() as u16; // copy the values as-is
                        }
                    } else {
                        for t in tc.iter_mut().take(ctx.img_n.min(3) as usize) {
                            // non 8-bit images will be larger
                            *t = ((ctx.get16be() & 255) as u32
                                * DEPTH_SCALE_TABLE[z.depth as usize] as u32)
                                as u8;
                        }
                    }
                }
            }
            t if t == png_type(b'I', b'D', b'A', b'T') => {
                if first {
                    return ctx.fail("first not IHDR");
                }
                if pal_img_n != 0 && pal_len == 0 {
                    return ctx.fail("no PLTE");
                }
                if scan == Scan::Header {
                    // header scan definitely stops at first IDAT
                    if pal_img_n != 0 {
                        ctx.img_n = pal_img_n;
                    }
                    return Ok(());
                }
                if c_length > (1u32 << 30) {
                    return ctx.fail("IDAT size limit");
                }
                if (ioff.wrapping_add(c_length) as i32) < (ioff as i32) {
                    return Err(Failed); // C returns 0 without setting a reason
                }
                if ioff + c_length > idata_limit {
                    if idata_limit == 0 {
                        idata_limit = if c_length > 4096 { c_length } else { 4096 };
                    }
                    while ioff + c_length > idata_limit {
                        idata_limit = idata_limit.wrapping_mul(2);
                    }
                    let extra = (idata_limit as usize).saturating_sub(idata.len());
                    if idata.try_reserve_exact(extra).is_err() {
                        return ctx.fail("outofmem");
                    }
                }
                if !ctx.getn_extend(&mut idata, c_length as usize) {
                    return ctx.fail("outofdata");
                }
                ioff += c_length;
            }
            t if t == png_type(b'I', b'E', b'N', b'D') => {
                if first {
                    return ctx.fail("first not IHDR");
                }
                if scan != Scan::Load {
                    return Ok(());
                }
                if idata_limit == 0 {
                    return ctx.fail("no IDAT");
                }
                // initial guess for decoded data size to avoid unnecessary reallocs
                let bpl = (ctx.img_x.wrapping_mul(z.depth as u32).wrapping_add(7)) / 8; // bytes per line, per component
                let raw_len = bpl
                    .wrapping_mul(ctx.img_y)
                    .wrapping_mul(ctx.img_n as u32)
                    .wrapping_add(ctx.img_y);
                let Some(expanded) = zlib_decode_malloc_guesssize_headerflag(
                    &idata[..ioff as usize],
                    raw_len as i32,
                    !is_iphone,
                    &mut ctx.reason,
                ) else {
                    return Err(Failed); // zlib should set error
                };
                drop(idata);
                let raw_len = expanded.len() as i32 as u32;
                if (req_comp == ctx.img_n + 1 && req_comp != 3 && pal_img_n == 0) || has_trans {
                    ctx.img_out_n = ctx.img_n + 1;
                } else {
                    ctx.img_out_n = ctx.img_n;
                }
                let mut out = create_png_image(
                    ctx,
                    &expanded,
                    raw_len,
                    ctx.img_out_n,
                    z.depth,
                    color,
                    interlace != 0,
                )?;
                if has_trans {
                    compute_transparency(ctx, &mut out, tc, tc16, ctx.img_out_n);
                }
                if is_iphone && ctx.cfg.convert_iphone_png && ctx.img_out_n > 2 {
                    de_iphone(ctx, &mut out);
                }
                if pal_img_n != 0 {
                    // pal_img_n == 3 or 4
                    ctx.img_n = pal_img_n; // record the actual colors we had
                    ctx.img_out_n = pal_img_n;
                    if req_comp >= 3 {
                        ctx.img_out_n = req_comp;
                    }
                    let Samples::U8(orig) = &out else {
                        return Err(Failed);
                    };
                    let expanded_pal = expand_png_palette(ctx, orig, &palette, ctx.img_out_n)?;
                    out = Samples::U8(expanded_pal);
                } else if has_trans {
                    // non-paletted image with tRNS -> source image has (constant) alpha
                    ctx.img_n += 1;
                }
                z.out = Some(out);
                // end of PNG chunk, read and skip CRC
                ctx.get32be();
                return Ok(());
            }
            _ => {
                // if critical, fail
                if first {
                    return ctx.fail("first not IHDR");
                }
                if c_type & (1 << 29) == 0 {
                    ctx.reason = Some(Reason::PngChunk(c_type.to_be_bytes()));
                    return Err(Failed);
                }
                ctx.skip(c_length as i32);
            }
        }
        // end of PNG chunk, read and skip CRC
        ctx.get32be();
    }
}

/// `stbi__png_load` / `stbi__do_png`
pub(crate) fn png_load(ctx: &mut Ctx, req_comp: i32) -> Res<Samples> {
    if !(0..=4).contains(&req_comp) {
        return ctx.fail("bad req_comp");
    }
    let mut p = PngState {
        depth: 0,
        out: None,
    };
    parse_png_file(ctx, &mut p, Scan::Load, req_comp)?;
    let mut result = p.out.take().ok_or(Failed)?;
    if req_comp != 0 && req_comp != ctx.img_out_n {
        let (inn, x, y) = (ctx.img_out_n, ctx.img_x, ctx.img_y);
        let r = match result {
            Samples::U8(v) => convert_format(ctx, v, inn, req_comp, x, y).map(Samples::U8),
            Samples::U16(v) => convert_format(ctx, v, inn, req_comp, x, y).map(Samples::U16),
        };
        ctx.img_out_n = req_comp;
        result = r?;
    }
    ctx.out.x = Some(ctx.img_x as i32);
    ctx.out.y = Some(ctx.img_y as i32);
    ctx.out.comp = Some(ctx.img_n);
    Ok(result)
}

/// `stbi__png_test`
pub(crate) fn png_test(ctx: &mut Ctx) -> bool {
    let r = check_png_header(ctx).is_ok();
    ctx.rewind();
    r
}

/// `stbi__png_info_raw`; returns the parse state (for the depth) on success.
fn png_info_raw(ctx: &mut Ctx, want_out: bool) -> Option<PngState> {
    let mut p = PngState {
        depth: 0,
        out: None,
    };
    if parse_png_file(ctx, &mut p, Scan::Header, 0).is_err() {
        ctx.rewind();
        return None;
    }
    if want_out {
        ctx.out.x = Some(ctx.img_x as i32);
        ctx.out.y = Some(ctx.img_y as i32);
        ctx.out.comp = Some(ctx.img_n);
    }
    Some(p)
}

/// `stbi__png_info`
pub(crate) fn png_info(ctx: &mut Ctx) -> bool {
    png_info_raw(ctx, true).is_some()
}

/// `stbi__png_is16`
pub(crate) fn png_is16(ctx: &mut Ctx) -> bool {
    let Some(p) = png_info_raw(ctx, false) else {
        return false;
    };
    if p.depth != 16 {
        ctx.rewind();
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::paeth;

    fn ref_paeth(a: i32, b: i32, c: i32) -> i32 {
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

    /// Same exhaustive check as upstream tests/test_png_paeth.c, run on the Rust translation.
    #[test]
    fn paeth_exhaustive() {
        for a in 0..256 {
            for b in 0..256 {
                for c in 0..256 {
                    assert_eq!(paeth(a, b, c), ref_paeth(a, b, c), "a={a} b={b} c={c}");
                }
            }
        }
    }
}
