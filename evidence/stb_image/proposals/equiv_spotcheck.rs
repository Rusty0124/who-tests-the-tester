//! Equivalence spot-check probe (falsification attempt for three mutants our triage
//! classified as E). Runs the normal differential (translated Rust core vs the C oracle,
//! the same compare the cargo-mutants judge uses) over a directory of hand-crafted
//! inputs named by SB_PROBE_DIR. A mutant is killed iff this test reports a divergence.
use sbh::corpus::Item;
use sbh::driver::{run_cmd, Opts};
use sbh::run::SubjectKind;
use std::sync::Arc;

fn opts() -> Opts {
    Opts {
        subject: SubjectKind::Core,
        cases: 30_000,
        seed: 12345,
        threads: 1,
        label: "equiv-spotcheck".into(),
        pattern_every: 0,
    }
}

#[test]
fn crafted_inputs_match_c() {
    let dir = match std::env::var("SB_PROBE_DIR") {
        Ok(d) => d,
        Err(_) => {
            eprintln!("SB_PROBE_DIR not set: nothing probed");
            return;
        }
    };
    let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(&dir)
        .expect("read SB_PROBE_DIR")
        .map(|e| e.expect("dirent").path())
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no files in dir");
    let items: Vec<Item> = files
        .iter()
        .map(|p| Item {
            name: p.file_name().unwrap().to_string_lossy().into_owned(),
            data: std::fs::read(p).expect("read input"),
        })
        .collect();
    println!("probe dir {}: {} files", dir, items.len());
    sbh::run::FAIL_FAST.store(true, std::sync::atomic::Ordering::Relaxed);
    let s = run_cmd(&opts(), "corpus", Arc::new(items));
    let t = s.total();
    println!(
        "compared={} divergences={} rust_panic={}",
        t.compared, t.divergences, t.rust_panic
    );
    for d in &s.divergence_samples {
        println!("DIVERGENCE: {}", d);
    }
    assert_eq!(t.rust_panic, 0, "rust panics: {:?}", s.panic_samples);
    assert_eq!(t.divergences, 0, "divergences: {:?}", s.divergence_samples);
    assert!(t.compared > 0, "nothing was compared");
}
