// Compiles the upstream C implementation (via oracle/fuzz_oracle.c, which includes upstream stb_image.h) with ASan
// (scalar JPEG paths, -fwrapv: the Rust matches the scalar C, rule 10; signed-overflow UB in the IDCT is then plain wrapping)
// into a static library linked into the fuzz targets. Only upstream C is built here.
use std::path::PathBuf;
use std::process::Command;
fn main() {
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("..");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed={}", root.join("oracle").display());
    let obj = out.join("oracle.o");
    let st = Command::new("clang")
        .args(["-O1", "-g", "-w", "-fno-strict-aliasing", "-fsanitize=address", "-fno-omit-frame-pointer", "-ftrivial-auto-var-init=zero", "-fwrapv", "-DSTBI_NO_SIMD", "-c"])
        .arg(format!("-I{}", root.join("upstream").display()))
        .arg(format!("-I{}", root.join("oracle").display()))
        .arg(root.join("oracle/fuzz_oracle.c"))
        .arg("-o")
        .arg(&obj)
        .status()
        .expect("clang");
    assert!(st.success());
    let lib = out.join("liboracle.a");
    let _ = std::fs::remove_file(&lib);
    assert!(Command::new("ar").arg("crs").arg(&lib).arg(&obj).status().unwrap().success());
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=oracle");
}
