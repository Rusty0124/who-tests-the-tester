//! Entry points for the differential harness to reach crate-private helpers (the sanitized C oracle exposes the
//! corresponding `static` functions through `oracle/worker_core.h`). Not part of the stable API.

use crate::convert;
use crate::ctx::Ctx;

pub fn addsizes_valid(a: i32, b: i32) -> bool {
    convert::addsizes_valid(a, b)
}
pub fn mul2sizes_valid(a: i32, b: i32) -> bool {
    convert::mul2sizes_valid(a, b)
}
pub fn mad2sizes_valid(a: i32, b: i32, add: i32) -> bool {
    convert::mad2sizes_valid(a, b, add)
}
pub fn mad3sizes_valid(a: i32, b: i32, c: i32, add: i32) -> bool {
    convert::mad3sizes_valid(a, b, c, add)
}
pub fn mad4sizes_valid(a: i32, b: i32, c: i32, d: i32, add: i32) -> bool {
    convert::mad4sizes_valid(a, b, c, d, add)
}
pub fn addints_valid(a: i32, b: i32) -> bool {
    convert::addints_valid(a, b)
}
pub fn mul2shorts_valid(a: i32, b: i32) -> bool {
    convert::mul2shorts_valid(a, b)
}

/// `stbi__convert_format` (`None` = failure; the reason is left in `ctx.reason`).
pub fn convert_format_u8(
    ctx: &mut Ctx,
    data: Vec<u8>,
    img_n: i32,
    req_comp: i32,
    x: u32,
    y: u32,
) -> Option<Vec<u8>> {
    convert::convert_format(ctx, data, img_n, req_comp, x, y).ok()
}
/// `stbi__convert_format16`
pub fn convert_format_u16(
    ctx: &mut Ctx,
    data: Vec<u16>,
    img_n: i32,
    req_comp: i32,
    x: u32,
    y: u32,
) -> Option<Vec<u16>> {
    convert::convert_format(ctx, data, img_n, req_comp, x, y).ok()
}
/// `stbi__hdr_to_ldr`
pub fn hdr_to_ldr(ctx: &mut Ctx, data: &[f32], x: i32, y: i32, comp: i32) -> Option<Vec<u8>> {
    convert::hdr_to_ldr(ctx, data, x, y, comp).ok()
}
/// `stbi__ldr_to_hdr`
pub fn ldr_to_hdr(ctx: &mut Ctx, data: Vec<u8>, x: i32, y: i32, comp: i32) -> Option<Vec<f32>> {
    convert::ldr_to_hdr(ctx, data, x, y, comp).ok()
}
