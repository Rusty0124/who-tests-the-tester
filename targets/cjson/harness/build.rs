// Builds the C oracle workers from the UPSTREAM cJSON.c (compiled verbatim inside oracle/worker.c).
// Only upstream C is compiled here; no Rust crate of this project is involved (checked by tools/verify_anticheat.sh).
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("..");
    for f in [
        "oracle/worker.c",
        "oracle/worker_core.h",
        "upstream/cJSON.c",
        "upstream/cJSON.h",
        "build_worker.sh",
    ] {
        println!("cargo:rerun-if-changed={}", root.join(f).display());
    }
    let out = root.join("../../build/cjson/workers");
    let st = Command::new("bash")
        .arg(root.join("build_worker.sh"))
        .arg(&out)
        .status()
        .expect("run build_worker.sh");
    assert!(st.success(), "building the C oracle workers failed");
    println!(
        "cargo:rustc-env=CJ_WORKER_DIR={}",
        out.canonicalize().unwrap().display()
    );
}
