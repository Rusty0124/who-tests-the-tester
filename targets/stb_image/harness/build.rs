// Builds the C oracle workers from the UPSTREAM stb_image.h (compiled verbatim inside oracle/worker.c).
// Only upstream C is compiled here; no Rust crate of this project is involved (checked by tools/verify_anticheat.sh).
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("..");
    println!(
        "cargo:rerun-if-changed={}",
        root.join("oracle/worker.c").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        root.join("oracle/worker_core.h").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        root.join("upstream/stb_image.h").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        root.join("build_worker.sh").display()
    );
    let out = root.join("../../build/stb_image/workers");
    let st = Command::new("bash")
        .arg(root.join("build_worker.sh"))
        .arg(&out)
        .status()
        .expect("run build_worker.sh");
    assert!(st.success(), "building the C oracle workers failed");
    println!(
        "cargo:rustc-env=SB_WORKER_DIR={}",
        out.canonicalize().unwrap().display()
    );
}
