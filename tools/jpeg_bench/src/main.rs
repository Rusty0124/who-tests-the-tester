//! Measure the Rust core and shim on a list of JPEG files. One path per line.
//! Output: path<TAB>core_ns<TAB>core_ok<TAB>shim_ns<TAB>shim_ok, median of 9 batches.
use std::env;
use std::hint::black_box;
use std::time::Instant;

fn median_ns<F: FnMut() -> usize>(mut f: F) -> f64 {
    let t = Instant::now();
    let mut it = 0u64;
    while t.elapsed().as_millis() < 40 {
        black_box(f());
        it += 1;
    }
    let it = it.max(1);
    let mut v = Vec::with_capacity(9);
    for _ in 0..9 {
        let t = Instant::now();
        for _ in 0..it { black_box(f()); }
        v.push(t.elapsed().as_nanos() as f64 / it as f64);
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn core_ok(d: &[u8]) -> bool {
    let mut ctx = stb_image_core::Ctx::from_memory(d, stb_image_core::Config::default());
    stb_image_core::load_u8(&mut ctx, 0).is_some()
}

fn shim_ok(d: &[u8]) -> bool {
    let (mut x, mut y, mut n) = (0, 0, 0);
    // SAFETY: d is a valid buffer; out-pointers are valid; the pointer is freed once.
    unsafe {
        let p = stb_image_shim::stbi_load_from_memory(d.as_ptr(), d.len() as i32, &mut x, &mut y, &mut n, 0);
        let ok = !p.is_null();
        stb_image_shim::stbi_image_free(p as *mut _);
        ok
    }
}

fn main() {
    let list = env::args().nth(1).expect("usage: jpeg-bench <list-file>");
    let text = std::fs::read_to_string(&list).expect("read list");
    for path in text.lines().map(str::trim).filter(|p| !p.is_empty()) {
        let d = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {}", path, e));
        let cok = core_ok(&d);
        let sok = shim_ok(&d);
        let cns = if cok { median_ns(|| {
            let mut ctx = stb_image_core::Ctx::from_memory(&d, stb_image_core::Config::default());
            stb_image_core::load_u8(&mut ctx, 0).map(|v| v.len()).unwrap_or(0)
        }) } else { 0.0 };
        let sns = if sok { median_ns(|| {
            let (mut x, mut y, mut n) = (0, 0, 0);
            // SAFETY: same as shim_ok; free once.
            unsafe {
                let p = stb_image_shim::stbi_load_from_memory(d.as_ptr(), d.len() as i32, &mut x, &mut y, &mut n, 0);
                let r = if p.is_null() { 0 } else { (x as usize) * (y as usize) * (n as usize) };
                stb_image_shim::stbi_image_free(p as *mut _);
                r
            }
        }) } else { 0.0 };
        println!("{}\t{:.0}\t{}\t{:.0}\t{}", path, cns, if cok { 1 } else { 0 }, sns, if sok { 1 } else { 0 });
    }
}
