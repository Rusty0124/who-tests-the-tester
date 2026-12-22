//! One load or info call for a fuzz artifact, through the Rust core or the shim.
//! The artifact is 8 control bytes (op, req_comp, flags, mode, sched...) + payload.
//! Usage: fuzz-measure <core|shim> <info|load> <file>
use std::env;
use std::ffi::CStr;
use std::fs;
use std::io::Write;

fn core_reason(ctx: &stb_image_core::Ctx) -> String {
    format!("{:?}", ctx.reason)
}

fn main() {
    let mode = env::args().nth(1).unwrap_or_default();
    let what = env::args().nth(2).unwrap_or_default();
    let path = env::args().nth(3).unwrap_or_default();
    let data = fs::read(&path).expect("read artifact");
    if data.len() < 8 {
        eprintln!("artifact shorter than the 8-byte control header");
        std::process::exit(2);
    }
    let op = (data[0] % 8) as i32;
    let req_comp = (data[1] % 6) as i32;
    let flags = data[2] & 7;
    let cb = data[3] & 1;
    if cb != 0 {
        eprintln!("callback mode unsupported");
        std::process::exit(2);
    }
    let payload = &data[8..];
    let mut out = std::io::stdout();
    if mode == "core" {
        let mut cfg = stb_image_core::Config::default();
        cfg.flip_vertically = flags & 1 != 0;
        cfg.unpremultiply = flags & 2 != 0;
        cfg.convert_iphone_png = flags & 4 != 0;
        let mut ctx = stb_image_core::Ctx::from_memory(payload, cfg);
        if what == "info" || op == 5 {
            let ok = stb_image_core::info(&mut ctx);
            let x = ctx.out.x.unwrap_or(0);
            let y = ctx.out.y.unwrap_or(0);
            let n = ctx.out.comp.unwrap_or(0);
            writeln!(out, "op={} req_comp={} flags={} mode=0 info={} dims={}x{} comp={}", op, req_comp, flags, ok as i32, x, y, n).unwrap();
        } else if op == 6 {
            writeln!(out, "op={} is16={}", op, stb_image_core::is_16bit(&mut ctx) as i32).unwrap();
        } else if op == 7 {
            writeln!(out, "op={} ishdr={}", op, stb_image_core::is_hdr(&mut ctx) as i32).unwrap();
        } else {
            let r = if op <= 2 {
                stb_image_core::load_u8(&mut ctx, req_comp).map(|v| v.len())
            } else if op == 3 {
                stb_image_core::load_u16(&mut ctx, req_comp).map(|v| v.len())
            } else {
                stb_image_core::load_f32(&mut ctx, req_comp).map(|v| v.len())
            };
            match r {
                Some(n) => writeln!(out, "op={} req_comp={} flags={} mode=0 load=success len={}", op, req_comp, flags, n).unwrap(),
                None => writeln!(out, "op={} req_comp={} flags={} mode=0 load=error reason={}", op, req_comp, flags, core_reason(&ctx)).unwrap(),
            }
        }
    } else if mode == "shim" {
        stb_image_shim::stbi_set_flip_vertically_on_load((flags & 1) as i32);
        stb_image_shim::stbi_set_unpremultiply_on_load((flags & 2) as i32);
        let (mut x, mut y, mut n) = (0, 0, 0);
        if what == "info" || op == 5 {
            let ok = unsafe {
                stb_image_shim::stbi_info_from_memory(payload.as_ptr(), payload.len() as i32, &mut x, &mut y, &mut n)
            };
            writeln!(out, "op={} req_comp={} flags={} mode=0 info={} dims={}x{} comp={}", op, req_comp, flags, ok, x, y, n).unwrap();
        } else if op == 6 {
            let ok = unsafe { stb_image_shim::stbi_is_16_bit_from_memory(payload.as_ptr(), payload.len() as i32) };
            writeln!(out, "op={} is16={}", op, ok).unwrap();
        } else if op == 7 {
            let ok = unsafe { stb_image_shim::stbi_is_hdr_from_memory(payload.as_ptr(), payload.len() as i32) };
            writeln!(out, "op={} ishdr={}", op, ok).unwrap();
        } else {
            let p = unsafe {
                if op <= 2 {
                    stb_image_shim::stbi_load_from_memory(payload.as_ptr(), payload.len() as i32, &mut x, &mut y, &mut n, req_comp) as *mut std::ffi::c_void
                } else if op == 3 {
                    stb_image_shim::stbi_load_16_from_memory(payload.as_ptr(), payload.len() as i32, &mut x, &mut y, &mut n, req_comp) as *mut std::ffi::c_void
                } else {
                    stb_image_shim::stbi_loadf_from_memory(payload.as_ptr(), payload.len() as i32, &mut x, &mut y, &mut n, req_comp) as *mut std::ffi::c_void
                }
            };
            if p.is_null() {
                let rp = stb_image_shim::stbi_failure_reason();
                let r = if rp.is_null() { "null".to_string() } else { unsafe { CStr::from_ptr(rp) }.to_string_lossy().into_owned() };
                writeln!(out, "op={} req_comp={} flags={} mode=0 load=error reason={}", op, req_comp, flags, r).unwrap();
            } else {
                let len = (x as usize) * (y as usize) * (n as usize);
                writeln!(out, "op={} req_comp={} flags={} mode=0 load=success dims={}x{} comp={} len={}", op, req_comp, flags, x, y, n, len).unwrap();
                unsafe { stb_image_shim::stbi_image_free(p); }
            }
        }
    } else {
        eprintln!("usage: fuzz-measure <core|shim> <info|load> <file>");
        std::process::exit(2);
    }
    out.flush().unwrap();
}
