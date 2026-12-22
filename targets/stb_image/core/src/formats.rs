//! Format sniffing (`stbi__*_test`) for every format, and the not-yet-translated loaders.
//! The tests are translated in full because they decide which loader runs and, through `stbi__rewind`
//! and the failure reason they leave behind, what the caller observes.

use crate::ctx::{Ctx, Res};

/// Which format `stbi__load_main` would pick (same test order).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Png,
    Bmp,
    Gif,
    Psd,
    Pic,
    Jpeg,
    Pnm,
    Hdr,
    Tga,
    Unknown,
}

impl Family {
    pub fn name(self) -> &'static str {
        match self {
            Family::Png => "png",
            Family::Bmp => "bmp",
            Family::Gif => "gif",
            Family::Psd => "psd",
            Family::Pic => "pic",
            Family::Jpeg => "jpeg",
            Family::Pnm => "pnm",
            Family::Hdr => "hdr",
            Family::Tga => "tga",
            Family::Unknown => "unknown",
        }
    }

    /// Formats whose decoder has been translated so far.
    pub fn translated(self) -> bool {
        matches!(self, Family::Png | Family::Jpeg)
    }
}

pub(crate) use crate::jpeg::jpeg_test;

fn bmp_test_raw(ctx: &mut Ctx) -> bool {
    if ctx.get8() != b'B' {
        return false;
    }
    if ctx.get8() != b'M' {
        return false;
    }
    ctx.get32le(); // discard filesize
    ctx.get16le(); // discard reserved
    ctx.get16le(); // discard reserved
    ctx.get32le(); // discard data offset
    let sz = ctx.get32le() as i32;
    matches!(sz, 12 | 40 | 56 | 108 | 124)
}

pub(crate) fn bmp_test(ctx: &mut Ctx) -> bool {
    let r = bmp_test_raw(ctx);
    ctx.rewind();
    r
}

fn gif_test_raw(ctx: &mut Ctx) -> bool {
    if ctx.get8() != b'G' || ctx.get8() != b'I' || ctx.get8() != b'F' || ctx.get8() != b'8' {
        return false;
    }
    let sz = ctx.get8();
    if sz != b'9' && sz != b'7' {
        return false;
    }
    ctx.get8() == b'a'
}

pub(crate) fn gif_test(ctx: &mut Ctx) -> bool {
    let r = gif_test_raw(ctx);
    ctx.rewind();
    r
}

pub(crate) fn psd_test(ctx: &mut Ctx) -> bool {
    let r = ctx.get32be() == 0x38425053;
    ctx.rewind();
    r
}

fn pic_is4(ctx: &mut Ctx, s: &[u8; 4]) -> bool {
    s.iter().all(|&b| ctx.get8() == b)
}

fn pic_test_core(ctx: &mut Ctx) -> bool {
    if !pic_is4(ctx, b"\x53\x80\xF6\x34") {
        return false;
    }
    for _ in 0..84 {
        ctx.get8();
    }
    pic_is4(ctx, b"PICT")
}

pub(crate) fn pic_test(ctx: &mut Ctx) -> bool {
    let r = pic_test_core(ctx);
    ctx.rewind();
    r
}

/// `stbi__pnm_test`: note that a successful test does NOT rewind (the loader continues after "P5"/"P6").
pub(crate) fn pnm_test(ctx: &mut Ctx) -> bool {
    let p = ctx.get8();
    let t = ctx.get8();
    if p != b'P' || (t != b'5' && t != b'6') {
        ctx.rewind();
        return false;
    }
    true
}

fn hdr_test_core(ctx: &mut Ctx, signature: &[u8]) -> bool {
    for &c in signature {
        if ctx.get8() != c {
            return false;
        }
    }
    ctx.rewind();
    true
}

pub(crate) fn hdr_test(ctx: &mut Ctx) -> bool {
    let mut r = hdr_test_core(ctx, b"#?RADIANCE\n");
    ctx.rewind();
    if !r {
        r = hdr_test_core(ctx, b"#?RGBE\n");
        ctx.rewind();
    }
    r
}

pub(crate) fn tga_test(ctx: &mut Ctx) -> bool {
    let res = tga_test_inner(ctx);
    ctx.rewind();
    res
}

fn tga_test_inner(ctx: &mut Ctx) -> bool {
    ctx.get8(); // discard Offset
    let tga_color_type = ctx.get8(); // color type
    if tga_color_type > 1 {
        return false; // only RGB or indexed allowed
    }
    let mut sz = ctx.get8(); // image type
    if tga_color_type == 1 {
        // colormapped (paletted) image
        if sz != 1 && sz != 9 {
            return false; // colortype 1 demands image type 1 or 9
        }
        ctx.skip(4); // skip index of first colormap entry and number of entries
        sz = ctx.get8(); // check bits per palette color entry
        if !matches!(sz, 8 | 15 | 16 | 24 | 32) {
            return false;
        }
        ctx.skip(4); // skip image x and y origin
    } else {
        // "normal" image w/o colormap
        if !matches!(sz, 2 | 3 | 10 | 11) {
            return false; // only RGB or grey allowed, +/- RLE
        }
        ctx.skip(9); // skip colormap specification and image x/y origin
    }
    if ctx.get16le() < 1 {
        return false; // test width
    }
    if ctx.get16le() < 1 {
        return false; // test height
    }
    sz = ctx.get8(); // bits per pixel
    if tga_color_type == 1 && sz != 8 && sz != 16 {
        return false; // for colormapped images, bpp is size of an index
    }
    matches!(sz, 8 | 15 | 16 | 24 | 32)
}

/// The sequence of tests of `stbi__load_main`, in order (PNG, BMP, GIF, PSD, PIC, JPEG, PNM, HDR, TGA).
pub fn detect(ctx: &mut Ctx) -> Family {
    if crate::png::png_test(ctx) {
        return Family::Png;
    }
    if bmp_test(ctx) {
        return Family::Bmp;
    }
    if gif_test(ctx) {
        return Family::Gif;
    }
    if psd_test(ctx) {
        return Family::Psd;
    }
    if pic_test(ctx) {
        return Family::Pic;
    }
    if jpeg_test(ctx) {
        return Family::Jpeg;
    }
    if pnm_test(ctx) {
        return Family::Pnm;
    }
    if hdr_test(ctx) {
        return Family::Hdr;
    }
    if tga_test(ctx) {
        return Family::Tga;
    }
    Family::Unknown
}

/// Loader for a family that is not translated yet.
pub(crate) fn load_untranslated<T>(ctx: &mut Ctx, _family: Family) -> Res<T> {
    ctx.fail("not translated")
}

pub(crate) fn png_test_pub(ctx: &mut Ctx) -> bool {
    crate::png::png_test(ctx)
}
