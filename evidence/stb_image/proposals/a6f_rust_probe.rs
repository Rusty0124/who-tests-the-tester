// A6f triage scratch probe (see A6F_MUTANT_CHECKS.md).
// Build: copy targets/stb_image/core to <scratch>/rustprobe/stb_image-core, then in <scratch>/rustprobe:
//   Cargo.toml: [package] name=triage_probe, edition 2021, [dependencies] stb_image-core = { path = "stb_image-core" }
//               [profile.release] opt-level=2, debug=1, overflow-checks=true
//   cargo build --release --offline
// Run: triage_probe <dir-of-.bin>   (memory mode; one line per vector)
//! A6f triage scratch probe: run the fixed vectors through stb_image-core (memory mode).
use stb_image_core::{detect, info, is_16bit, is_hdr, load_u8, Config, Ctx};
use std::env;

fn fnv(p: &[u8]) -> u64 {
    let mut h: u64 = 1469598103934665603;
    for &b in p { h ^= b as u64; h = h.wrapping_mul(1099511628211); }
    h
}

fn main() {
    let mut args = env::args().skip(1);
    let dir = args.next().expect("usage: triage_probe <dir>");
    let mut files: Vec<_> = std::fs::read_dir(&dir).unwrap()
        .filter_map(|e| e.ok()).map(|e| e.path())
        .filter(|p| p.extension().map(|x| x == "bin").unwrap_or(false))
        .collect();
    files.sort();
    for p in files {
        let data = std::fs::read(&p).unwrap();
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        let cfg = Config::default();
        let fam = detect(&mut Ctx::from_memory(&data, cfg)) as i32;
        let mut c = Ctx::from_memory(&data, cfg);
        let ret = info(&mut c);
        let (x, y, comp) = (c.out.x, c.out.y, c.out.comp);
        let reason = c.reason.as_ref().map(|r| String::from_utf8_lossy(&r.to_c_bytes()).to_string());
        let mut c = Ctx::from_memory(&data, cfg);
        let i16 = is_16bit(&mut c);
        let mut c = Ctx::from_memory(&data, cfg);
        let ih = is_hdr(&mut c);
        let mut c = Ctx::from_memory(&data, cfg);
        let px = load_u8(&mut c, 0);
        let lreason = c.reason.as_ref().map(|r| String::from_utf8_lossy(&r.to_c_bytes()).to_string());
        let (lr, llen, lhash) = match &px {
            Some(v) => (1, v.len() as i64, fnv(v)),
            None => (0, -1, 0),
        };
        println!("{:<30} fam={} info_ret={} x={} y={} comp={} info_reason={:?} is16={} ishdr={} load_ret={} llen={} lhash={:016x} load_reason={:?}",
            name, fam, ret as i32, x.unwrap_or(-12345), y.unwrap_or(-12345), comp.unwrap_or(-12345), reason,
            i16 as i32, ih as i32, lr, llen, lhash, lreason);
    }
}
