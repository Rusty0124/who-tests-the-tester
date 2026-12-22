#![forbid(unsafe_code)]
//! Safe-Rust translation of `stb_image.h` v2.30 (default configuration; see BENCHMARK.md).
//!
//! * No global state: flip / unpremultiply / iPhone / gamma settings travel in [`Config`].
//! * The C failure reason is a global that survives successful calls; here it is a side channel
//!   (`Ctx::reason`) which the caller (the shim) merges into its own thread-local.
//! * `int *x, *y, *comp` out-parameters are `Ctx::out`.

// Style-only lint: `chunks_exact(N)` mirrors the C per-pixel loops and is clearer than `as_chunks` here.
#![allow(clippy::chunks_exact_to_as_chunks)]
// Style-only lint: index loops in the JPEG output stage mirror the C pixel loops.
#![allow(clippy::needless_range_loop)]

mod convert;
mod ctx;
mod formats;
mod info;
mod jpeg;
mod png;
#[doc(hidden)]
pub mod testhooks;
mod zlib;

pub use ctx::{ByteSource, Config, Ctx, Failed, OutParams, Reason};
pub use formats::{detect, Family};
pub use zlib::{zlib_decode_buffer, zlib_decode_malloc_guesssize_headerflag};

use convert::{
    convert_16_to_8, convert_8_to_16, convert_format, hdr_to_ldr, ldr_to_hdr, vertical_flip,
};

/// `STBI_MAX_DIMENSIONS`
pub const MAX_DIMENSIONS: u32 = 1 << 24;

/// Decoded samples as produced by a loader (C: `void*` + `ri.bits_per_channel`).
pub enum Samples {
    U8(Vec<u8>),
    U16(Vec<u16>),
}

fn load_main(ctx: &mut Ctx, req_comp: i32) -> ctx::Res<Samples> {
    // test the formats with a very explicit header first, then the ones prone to false positives
    if formats::png_test_pub(ctx) {
        return png::png_load(ctx, req_comp);
    }
    let fam = detect_after_png(ctx);
    match fam {
        Family::Unknown => ctx.fail("unknown image type"),
        Family::Jpeg => jpeg::jpeg_load(ctx, req_comp),
        f => formats::load_untranslated(ctx, f),
    }
}

fn detect_after_png(ctx: &mut Ctx) -> Family {
    // the remaining tests in load_main order (PNG already failed and rewound)
    if formats::bmp_test(ctx) {
        return Family::Bmp;
    }
    if formats::gif_test(ctx) {
        return Family::Gif;
    }
    if formats::psd_test(ctx) {
        return Family::Psd;
    }
    if formats::pic_test(ctx) {
        return Family::Pic;
    }
    if formats::jpeg_test(ctx) {
        return Family::Jpeg;
    }
    if formats::pnm_test(ctx) {
        return Family::Pnm;
    }
    if formats::hdr_test(ctx) {
        return Family::Hdr;
    }
    if formats::tga_test(ctx) {
        return Family::Tga;
    }
    Family::Unknown
}

fn xy(ctx: &Ctx) -> (i32, i32) {
    (ctx.out.x.unwrap_or(0), ctx.out.y.unwrap_or(0))
}

fn channels_out(ctx: &Ctx, req_comp: i32) -> i32 {
    if req_comp != 0 {
        req_comp
    } else {
        ctx.out.comp.unwrap_or(0)
    }
}

/// `stbi__load_and_postprocess_8bit`
pub fn load_u8(ctx: &mut Ctx, req_comp: i32) -> Option<Vec<u8>> {
    let result = load_main(ctx, req_comp).ok()?;
    let (x, y) = xy(ctx);
    let ch = channels_out(ctx, req_comp);
    let mut v = match result {
        Samples::U8(v) => v,
        Samples::U16(v) => convert_16_to_8(ctx, v, x, y, ch).ok()?,
    };
    if ctx.cfg.flip_vertically {
        vertical_flip(&mut v, x, y, ch);
    }
    Some(v)
}

/// `stbi__load_and_postprocess_16bit`
pub fn load_u16(ctx: &mut Ctx, req_comp: i32) -> Option<Vec<u16>> {
    let result = load_main(ctx, req_comp).ok()?;
    let (x, y) = xy(ctx);
    let ch = channels_out(ctx, req_comp);
    let mut v = match result {
        Samples::U16(v) => v,
        Samples::U8(v) => convert_8_to_16(ctx, v, x, y, ch).ok()?,
    };
    if ctx.cfg.flip_vertically {
        vertical_flip(&mut v, x, y, ch);
    }
    Some(v)
}

/// `stbi__loadf_main` (HDR float loading arrives with the HDR translation; LDR images are converted).
pub fn load_f32(ctx: &mut Ctx, req_comp: i32) -> Option<Vec<f32>> {
    if formats::hdr_test(ctx) {
        ctx.err("not translated");
        return None;
    }
    let data = load_u8(ctx, req_comp);
    match data {
        Some(d) => {
            let (x, y) = xy(ctx);
            let ch = channels_out(ctx, req_comp);
            ldr_to_hdr(ctx, d, x, y, ch).ok()
        }
        None => {
            ctx.err("unknown image type");
            None
        }
    }
}

fn info_main(ctx: &mut Ctx) -> bool {
    if jpeg::jpeg_info(ctx) {
        return true;
    }
    if png::png_info(ctx) {
        return true;
    }
    if info::gif_info(ctx) {
        return true;
    }
    if info::bmp_info(ctx) {
        return true;
    }
    if info::psd_info(ctx) {
        return true;
    }
    if info::pic_info(ctx) {
        return true;
    }
    if info::pnm_info(ctx, true) != 0 {
        return true;
    }
    if info::hdr_info(ctx) {
        return true;
    }
    // test tga last because it's a crappy test!
    if info::tga_info(ctx) {
        return true;
    }
    ctx.fail::<()>("unknown image type").is_ok()
}

/// `stbi__info_main`; results in `ctx.out`.
pub fn info(ctx: &mut Ctx) -> bool {
    info_main(ctx)
}

/// `stbi__is_16_main`
pub fn is_16bit(ctx: &mut Ctx) -> bool {
    png::png_is16(ctx) || info::psd_is16(ctx) || info::pnm_is16(ctx)
}

/// `stbi__hdr_test` on a fresh context (`stbi_is_hdr_*`)
pub fn is_hdr(ctx: &mut Ctx) -> bool {
    formats::hdr_test(ctx)
}

#[allow(dead_code)]
fn _keep(_: Failed) {
    let _ = (convert_format::<u8>, hdr_to_ldr);
}
