//! Size-overflow helpers, channel conversion, bit-depth conversion, vertical flip, LDR<->HDR.
//! All integer arithmetic mirrors the C `int` semantics; where C would overflow (UB) we wrap.

use crate::ctx::{Ctx, Failed, Res};

pub(crate) fn addsizes_valid(a: i32, b: i32) -> bool {
    if b < 0 {
        return false;
    }
    a <= i32::MAX - b
}

pub(crate) fn mul2sizes_valid(a: i32, b: i32) -> bool {
    if a < 0 || b < 0 {
        return false;
    }
    if b == 0 {
        return true;
    }
    a <= i32::MAX / b
}

pub(crate) fn mad2sizes_valid(a: i32, b: i32, add: i32) -> bool {
    mul2sizes_valid(a, b) && addsizes_valid(a.wrapping_mul(b), add)
}

pub(crate) fn mad3sizes_valid(a: i32, b: i32, c: i32, add: i32) -> bool {
    mul2sizes_valid(a, b)
        && mul2sizes_valid(a.wrapping_mul(b), c)
        && addsizes_valid(a.wrapping_mul(b).wrapping_mul(c), add)
}

pub(crate) fn mad4sizes_valid(a: i32, b: i32, c: i32, d: i32, add: i32) -> bool {
    mul2sizes_valid(a, b)
        && mul2sizes_valid(a.wrapping_mul(b), c)
        && mul2sizes_valid(a.wrapping_mul(b).wrapping_mul(c), d)
        && addsizes_valid(a.wrapping_mul(b).wrapping_mul(c).wrapping_mul(d), add)
}

/// `stbi__addints_valid`
#[allow(dead_code)]
pub(crate) fn addints_valid(a: i32, b: i32) -> bool {
    if (a >= 0) != (b >= 0) {
        return true;
    }
    if a < 0 && b < 0 {
        return a >= i32::MIN - b;
    }
    a <= i32::MAX - b
}

/// `stbi__mul2shorts_valid`
#[allow(dead_code)]
pub(crate) fn mul2shorts_valid(a: i32, b: i32) -> bool {
    let (smax, smin) = (i16::MAX as i32, i16::MIN as i32);
    if b == 0 || b == -1 {
        return true;
    }
    if (a >= 0) == (b >= 0) {
        return a <= smax / b;
    }
    if b < 0 {
        return a <= smin / b;
    }
    a >= smin / b
}

/// A `malloc(bytes)` that can fail without aborting: an empty vector with that capacity (nothing is touched,
/// like an untouched malloc block). `None` = allocation failure.
pub(crate) fn try_vec<T>(elems: usize) -> Option<Vec<T>> {
    let mut v = Vec::new();
    v.try_reserve_exact(elems).ok()?;
    Some(v)
}

/// `stbi__malloc(size)` where `size` is a C `int`-derived value converted to `size_t` (negative => huge => NULL).
pub(crate) fn malloc_sized<T>(bytes: i64) -> Option<Vec<T>> {
    if bytes < 0 {
        return None;
    }
    let sz = std::mem::size_of::<T>().max(1);
    try_vec::<T>((bytes as usize) / sz)
}

/// `stbi__compute_y`
#[inline]
pub(crate) fn compute_y(r: i32, g: i32, b: i32) -> u8 {
    (((r * 77) + (g * 150) + (29 * b)) >> 8) as u8
}

#[inline]
fn compute_y_16(r: i32, g: i32, b: i32) -> u16 {
    (((r * 77) + (g * 150) + (29 * b)) >> 8) as u16
}

/// Sample type for 8- and 16-bit conversion (alpha "opaque" value + luminance).
pub(crate) trait Sample: Copy + Default {
    const OPAQUE: Self;
    fn lum(r: Self, g: Self, b: Self) -> Self;
}
impl Sample for u8 {
    const OPAQUE: u8 = 255;
    #[inline]
    fn lum(r: u8, g: u8, b: u8) -> u8 {
        compute_y(r as i32, g as i32, b as i32)
    }
}
impl Sample for u16 {
    const OPAQUE: u16 = 0xffff;
    #[inline]
    fn lum(r: u16, g: u16, b: u16) -> u16 {
        compute_y_16(r as i32, g as i32, b as i32)
    }
}

/// `stbi__convert_format` / `stbi__convert_format16`: convert interleaved `img_n` channels to `req_comp`.
/// On a bad combination (C: `STBI_ASSERT` abort), we return the "unsupported" error instead (deliberate fix).
pub(crate) fn convert_format<T: Sample>(
    ctx: &mut Ctx,
    data: Vec<T>,
    img_n: i32,
    req_comp: i32,
    x: u32,
    y: u32,
) -> Res<Vec<T>> {
    if req_comp == img_n {
        return Ok(data);
    }
    if !(1..=4).contains(&req_comp) || !(1..=4).contains(&img_n) {
        return ctx.fail("unsupported");
    }
    let (rc, inn) = (req_comp as usize, img_n as usize);
    let esz = std::mem::size_of::<T>() as i32;
    // C: stbi__malloc_mad3(req_comp, x, y, 0) (8-bit) or malloc(req_comp * x * y * 2) (16-bit; unsigned arithmetic)
    let ok = if esz == 1 {
        mad3sizes_valid(req_comp, x as i32, y as i32, 0)
    } else {
        true
    };
    let bytes: i64 = if esz == 1 {
        (req_comp as i64)
            .wrapping_mul(x as i64)
            .wrapping_mul(y as i64)
    } else {
        ((req_comp as u32)
            .wrapping_mul(x)
            .wrapping_mul(y)
            .wrapping_mul(2)) as i64
    };
    let good_cap = if ok { malloc_sized::<T>(bytes) } else { None };
    let Some(mut good) = good_cap else {
        return ctx.fail("outofmem");
    };
    let (xs, ys) = (x as usize, y as usize);
    for j in 0..ys {
        let src = &data[j * xs * inn..(j + 1) * xs * inn];
        match (inn, rc) {
            (1, 2) => src
                .iter()
                .for_each(|&s| good.extend_from_slice(&[s, T::OPAQUE])),
            (1, 3) => src.iter().for_each(|&s| good.extend_from_slice(&[s, s, s])),
            (1, 4) => src
                .iter()
                .for_each(|&s| good.extend_from_slice(&[s, s, s, T::OPAQUE])),
            (2, 1) => src.chunks_exact(2).for_each(|p| good.push(p[0])),
            (2, 3) => src
                .chunks_exact(2)
                .for_each(|p| good.extend_from_slice(&[p[0], p[0], p[0]])),
            (2, 4) => src
                .chunks_exact(2)
                .for_each(|p| good.extend_from_slice(&[p[0], p[0], p[0], p[1]])),
            (3, 4) => src
                .chunks_exact(3)
                .for_each(|p| good.extend_from_slice(&[p[0], p[1], p[2], T::OPAQUE])),
            (3, 1) => src
                .chunks_exact(3)
                .for_each(|p| good.push(T::lum(p[0], p[1], p[2]))),
            (3, 2) => src
                .chunks_exact(3)
                .for_each(|p| good.extend_from_slice(&[T::lum(p[0], p[1], p[2]), T::OPAQUE])),
            (4, 1) => src
                .chunks_exact(4)
                .for_each(|p| good.push(T::lum(p[0], p[1], p[2]))),
            (4, 2) => src
                .chunks_exact(4)
                .for_each(|p| good.extend_from_slice(&[T::lum(p[0], p[1], p[2]), p[3]])),
            (4, 3) => src
                .chunks_exact(4)
                .for_each(|p| good.extend_from_slice(&[p[0], p[1], p[2]])),
            _ => return ctx.fail("unsupported"),
        }
    }
    Ok(good)
}

/// `stbi__convert_16_to_8`
pub(crate) fn convert_16_to_8(
    ctx: &mut Ctx,
    orig: Vec<u16>,
    w: i32,
    h: i32,
    channels: i32,
) -> Res<Vec<u8>> {
    let img_len = w.wrapping_mul(h).wrapping_mul(channels);
    let Some(mut reduced) = malloc_sized::<u8>(img_len as i64) else {
        return ctx.fail("outofmem");
    };
    let n = (img_len.max(0) as usize).min(orig.len());
    reduced.extend(orig[..n].iter().map(|&v| ((v >> 8) & 0xff) as u8));
    Ok(reduced)
}

/// `stbi__convert_8_to_16`
pub(crate) fn convert_8_to_16(
    ctx: &mut Ctx,
    orig: Vec<u8>,
    w: i32,
    h: i32,
    channels: i32,
) -> Res<Vec<u16>> {
    let img_len = w.wrapping_mul(h).wrapping_mul(channels);
    let Some(mut enlarged) = malloc_sized::<u16>(img_len.wrapping_mul(2) as i64) else {
        return ctx.fail("outofmem");
    };
    let n = (img_len.max(0) as usize).min(orig.len());
    enlarged.extend(orig[..n].iter().map(|&v| ((v as u16) << 8) + v as u16));
    Ok(enlarged)
}

/// `stbi__vertical_flip` on `T`-typed samples (`channels` samples per pixel).
pub(crate) fn vertical_flip<T: Copy>(img: &mut [T], w: i32, h: i32, channels: i32) {
    let row_len = (w.max(0) as usize) * (channels.max(0) as usize);
    let h = h.max(0) as usize;
    if row_len == 0 {
        return;
    }
    for row in 0..(h >> 1) {
        let a = row * row_len;
        let b = (h - row - 1) * row_len;
        if b + row_len > img.len() {
            return;
        }
        let (lo, hi) = img.split_at_mut(b);
        lo[a..a + row_len].swap_with_slice(&mut hi[..row_len]);
    }
}

/// `stbi__ldr_to_hdr`
pub(crate) fn ldr_to_hdr(ctx: &mut Ctx, data: Vec<u8>, x: i32, y: i32, comp: i32) -> Res<Vec<f32>> {
    if !mad4sizes_valid(x, y, comp, 4, 0) {
        return ctx.fail("outofmem");
    }
    let Some(mut output) = try_vec::<f32>((x as usize) * (y as usize) * (comp as usize)) else {
        return ctx.fail("outofmem");
    };
    let n = if comp & 1 != 0 { comp } else { comp - 1 } as usize;
    let comp = comp as usize;
    let (gamma, scale) = (ctx.cfg.l2h_gamma, ctx.cfg.l2h_scale);
    for px in data
        .chunks_exact(comp.max(1))
        .take((x as usize) * (y as usize))
    {
        for &v in &px[..n] {
            output
                .push(((((v as f32) / 255.0f32) as f64).powf(gamma as f64) * scale as f64) as f32);
        }
        for &v in &px[n..comp] {
            output.push(v as f32 / 255.0f32);
        }
    }
    Ok(output)
}

/// `stbi__hdr_to_ldr`
pub(crate) fn hdr_to_ldr(ctx: &mut Ctx, data: &[f32], x: i32, y: i32, comp: i32) -> Res<Vec<u8>> {
    if !mad3sizes_valid(x, y, comp, 0) {
        return ctx.fail("outofmem");
    }
    let Some(mut output) = try_vec::<u8>((x as usize) * (y as usize) * (comp as usize)) else {
        return ctx.fail("outofmem");
    };
    let n = if comp & 1 != 0 { comp } else { comp - 1 } as usize;
    let comp = comp as usize;
    let (gamma_i, scale_i) = (ctx.cfg.h2l_gamma_i, ctx.cfg.h2l_scale_i);
    let clamp = |z: f32| -> u8 {
        let z = if z < 0.0 { 0.0 } else { z };
        let z = if z > 255.0 { 255.0 } else { z };
        z as i32 as u8
    };
    for px in data
        .chunks_exact(comp.max(1))
        .take((x as usize) * (y as usize))
    {
        for &v in &px[..n] {
            let z = ((v * scale_i) as f64).powf(gamma_i as f64) as f32 * 255.0 + 0.5;
            output.push(clamp(z));
        }
        if n < comp {
            output.push(clamp(px[n] * 255.0 + 0.5));
        }
    }
    Ok(output)
}

#[allow(unused)]
fn _unused(_: Failed) {}
