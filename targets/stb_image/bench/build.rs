// Builds the upstream C implementation three ways (-O2 default, -O3, -O2 -DSTBI_NO_SIMD) and renames the public
// stbi_* symbols with a prefix so the three can coexist in one binary next to the Rust shim.
use std::path::PathBuf;
use std::process::Command;
fn main() {
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("..");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    println!(
        "cargo:rerun-if-changed={}",
        root.join("oracle/impl.c").display()
    );
    let syms: Vec<String> =
        std::fs::read_to_string(root.join("../../evidence/stb_image/abi_inventory.txt"))
            .unwrap()
            .split_whitespace()
            .map(String::from)
            .collect();
    for (pre, flags) in [
        ("c2_", vec!["-O2"]),
        ("c3_", vec!["-O3"]),
        ("cn_", vec!["-O2", "-DSTBI_NO_SIMD"]),
    ] {
        let obj = out.join(format!("{pre}raw.o"));
        let mut cmd = Command::new("clang");
        cmd.args(&flags)
            .args(["-w", "-fno-strict-aliasing", "-c"])
            .arg(format!("-I{}", root.join("upstream").display()))
            .arg(root.join("oracle/impl.c"))
            .arg("-o")
            .arg(&obj);
        assert!(cmd.status().unwrap().success());
        let map = out.join(format!("{pre}map.txt"));
        std::fs::write(
            &map,
            syms.iter()
                .map(|s| format!("{s} {pre}{s}\n"))
                .collect::<String>(),
        )
        .unwrap();
        let obj2 = out.join(format!("{pre}impl.o"));
        assert!(Command::new("llvm-objcopy")
            .arg(format!("--redefine-syms={}", map.display()))
            .arg(&obj)
            .arg(&obj2)
            .status()
            .unwrap()
            .success());
        let lib = out.join(format!("lib{pre}impl.a"));
        let _ = std::fs::remove_file(&lib);
        assert!(Command::new("ar")
            .arg("crs")
            .arg(&lib)
            .arg(&obj2)
            .status()
            .unwrap()
            .success());
        println!("cargo:rustc-link-lib=static={pre}impl");
    }
    println!("cargo:rustc-link-search=native={}", out.display());
}
