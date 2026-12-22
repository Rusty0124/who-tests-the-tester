//! sbbench: Rust core / shim vs the upstream C (three builds), same input bytes, median-of-batches timing.
//! Contains FFI to the renamed C objects (test code; unsafe is confined to the `c` module).
use sbh::pnggen;
use sbh::rng::Rng;
use stb_image_core as core;
use std::hint::black_box;
use std::time::Instant;

mod c {
    use std::ffi::{c_int, c_void};
    macro_rules! decl {
        ($pre:ident, $load:ident, $free:ident) => {
            extern "C" {
                fn $load(
                    buf: *const u8,
                    len: c_int,
                    x: *mut c_int,
                    y: *mut c_int,
                    comp: *mut c_int,
                    req: c_int,
                ) -> *mut u8;
                fn $free(p: *mut c_void);
            }
            pub mod $pre {
                /// Decode with the C library; returns the pixel count (to keep the work observable).
                pub fn load(d: &[u8], req: i32) -> usize {
                    let (mut x, mut y, mut n) = (0, 0, 0);
                    // SAFETY: `d` is a valid buffer of d.len() bytes; x/y/n are valid out-pointers; the returned pointer
                    // (NULL or malloc'd by the C library) is released with the matching free function exactly once.
                    unsafe {
                        let p =
                            super::$load(d.as_ptr(), d.len() as i32, &mut x, &mut y, &mut n, req);
                        let r = if p.is_null() {
                            0
                        } else {
                            x as usize * y as usize * (if req == 0 { n } else { req }) as usize
                        };
                        super::$free(p as *mut _);
                        r
                    }
                }
            }
        };
    }
    decl!(o2, c2_stbi_load_from_memory, c2_stbi_image_free);
    decl!(o3, c3_stbi_load_from_memory, c3_stbi_image_free);
    decl!(nosimd, cn_stbi_load_from_memory, cn_stbi_image_free);
}

fn rust_core(d: &[u8], req: i32) -> usize {
    let mut ctx = core::Ctx::from_memory(d, core::Config::default());
    core::load_u8(&mut ctx, req).map(|v| v.len()).unwrap_or(0)
}

fn rust_shim(d: &[u8], req: i32) -> usize {
    let (mut x, mut y, mut n) = (0, 0, 0);
    // SAFETY: valid buffer + out-pointers; the shim returns NULL or a malloc'd block which `stbi_image_free` releases.
    unsafe {
        let p = stb_image_shim::stbi_load_from_memory(
            d.as_ptr(),
            d.len() as i32,
            &mut x,
            &mut y,
            &mut n,
            req,
        );
        let r = if p.is_null() {
            0
        } else {
            x as usize * y as usize * (if req == 0 { n } else { req }) as usize
        };
        stb_image_shim::stbi_image_free(p as *mut _);
        r
    }
}

fn median_ns(f: &dyn Fn() -> usize) -> f64 {
    // calibrate: iterations so that a batch takes >= ~40 ms
    let t = Instant::now();
    let mut it = 0u64;
    while t.elapsed().as_millis() < 40 {
        black_box(f());
        it += 1;
    }
    let it = it.max(1);
    let mut v = vec![];
    for _ in 0..9 {
        let t = Instant::now();
        for _ in 0..it {
            black_box(f());
        }
        v.push(t.elapsed().as_nanos() as f64 / it as f64);
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

struct Img {
    name: String,
    group: &'static str,
    data: Vec<u8>,
    req: i32,
}

fn images() -> Vec<Img> {
    let mut v = vec![];
    let root = sbh::corpus::repo_root();
    for f in ["map_01", "map_02", "map_03", "atari_8bit_font_revised"] {
        if let Ok(d) = std::fs::read(root.join(format!("targets/stb_image/upstream/data/{f}.png")))
        {
            v.push(Img {
                name: format!("upstream/{f}.png"),
                group: "png",
                data: d,
                req: 0,
            });
        }
    }
    let mut rng = Rng::new(42);
    for (name, color, depth, interlace, filter, level, style, w, h, req) in [
        (
            "rgba8_1024_f5_smooth",
            6u8,
            8u8,
            false,
            5u8,
            6u8,
            1u8,
            1024u32,
            1024u32,
            0,
        ),
        ("rgb8_1024_noise", 2, 8, false, 5, 6, 0, 1024, 1024, 0),
        ("rgb8_1024_to_rgba", 2, 8, false, 5, 6, 1, 1024, 1024, 4),
        ("gray8_2048", 0, 8, false, 4, 6, 1, 2048, 2048, 0),
        ("rgba16_512", 6, 16, false, 5, 6, 1, 512, 512, 0),
        ("rgb8_interlaced_768", 2, 8, true, 5, 6, 1, 768, 768, 0),
        ("palette8_1024", 3, 8, false, 5, 6, 3, 1024, 1024, 0),
        ("gray1_2048", 0, 1, false, 5, 6, 3, 2048, 2048, 0),
        ("rgb8_stored_blocks", 2, 8, false, 0, 0, 1, 512, 512, 0),
        ("small_32x32_rgba", 6, 8, false, 5, 6, 0, 32, 32, 0),
    ] {
        let spec = pnggen::PngSpec {
            w,
            h,
            color,
            depth,
            interlace,
            filter,
            palette_n: 200,
            oob_index: false,
            trns: false,
            idat_chunks: 1,
            level,
            iphone: false,
            style,
            extra_chunks: 0,
        };
        v.push(Img {
            name: name.into(),
            group: "png",
            data: pnggen::build(&mut rng, &spec),
            req,
        });
    }
    v
}

fn main() {
    let imgs = images();
    if let Some(dir) = std::env::args()
        .nth(2)
        .filter(|_| std::env::args().nth(1).as_deref() == Some("--dump-images"))
    {
        std::fs::create_dir_all(&dir).unwrap();
        for im in &imgs {
            std::fs::write(format!("{dir}/{}.png", im.name.replace('/', "_")), &im.data).unwrap();
        }
        return;
    }
    println!(
        "{:<26} {:>9} {:>11} {:>11} {:>11} {:>11} {:>8} {:>8}",
        "image",
        "bytes",
        "C -O2 (ns)",
        "C -O3 (ns)",
        "core (ns)",
        "shim (ns)",
        "core/O2",
        "shim/O2"
    );
    let mut json = vec![];
    let mut ratios: std::collections::BTreeMap<&str, Vec<f64>> = Default::default();
    for im in &imgs {
        // sanity: all implementations agree on the output size
        let r0 = c::o2::load(&im.data, im.req);
        assert_eq!(
            r0,
            rust_core(&im.data, im.req),
            "core size mismatch on {}",
            im.name
        );
        assert_eq!(
            r0,
            rust_shim(&im.data, im.req),
            "shim size mismatch on {}",
            im.name
        );
        let d = &im.data;
        let (o2, o3, ns, core_t, shim_t) = (
            median_ns(&|| c::o2::load(d, im.req)),
            median_ns(&|| c::o3::load(d, im.req)),
            median_ns(&|| c::nosimd::load(d, im.req)),
            median_ns(&|| rust_core(d, im.req)),
            median_ns(&|| rust_shim(d, im.req)),
        );
        println!(
            "{:<26} {:>9} {:>11.0} {:>11.0} {:>11.0} {:>11.0} {:>7.2}x {:>7.2}x",
            im.name,
            im.data.len(),
            o2,
            o3,
            core_t,
            shim_t,
            core_t / o2,
            shim_t / o2
        );
        ratios.entry(im.group).or_default().push(core_t / o2);
        json.push(format!(
            "{{\"name\":\"{}\",\"group\":\"{}\",\"bytes\":{},\"c_o2_ns\":{:.0},\"c_o3_ns\":{:.0},\"c_nosimd_ns\":{:.0},\"core_ns\":{:.0},\"shim_ns\":{:.0},\"ratio\":{:.4},\"ratio_vs_o3\":{:.4},\"shim_ratio\":{:.4}}}",
            im.name, im.group, im.data.len(), o2, o3, ns, core_t, shim_t, core_t / o2, core_t / o3, shim_t / o2
        ));
    }
    if let Some(p) = std::env::args().nth(1) {
        let groups: Vec<String> = ratios
            .iter()
            .map(|(g, v)| {
                let mut s = v.clone();
                s.sort_by(|a, b| a.partial_cmp(b).unwrap());
                format!("\"{g}\":{{\"ratio\":{:.4}}}", s[s.len() / 2])
            })
            .collect();
        std::fs::write(p, format!("{{\"flags\":\"C: clang -O2 / -O3 single TU, no LTO; Rust: opt-level=3 lto=fat codegen-units=1 panic=abort (profile bench), no target-cpu=native on either side\",\"results\":[{}],\"groups\":{{{}}}}}\n", json.join(","), groups.join(","))).unwrap();
    }
}
