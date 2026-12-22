//! `cargo test` differential smoke run: the Rust core against the sanitized C on the corpus, a truncation sweep and
//! generated/mutated JSON. With nothing translated, every case must come back unsupported: an untranslated family must
//! never be counted as compared (let alone as a pass).
use cjh::corpus::load_corpus;
use cjh::driver::{run_cmd, Opts};
use cjh::run::SubjectKind;
use std::sync::Arc;

fn opts() -> Opts {
    Opts {
        subject: SubjectKind::Core,
        cases: 5_000,
        seed: 12345,
        threads: 4,
        label: "test".into(),
        pattern_every: 0,
    }
}

fn check(cmd: &str) {
    cjh::run::FAIL_FAST.store(true, std::sync::atomic::Ordering::Relaxed);
    let corpus = Arc::new(load_corpus());
    assert!(
        corpus.len() >= 20,
        "corpus not found ({} files)",
        corpus.len()
    );
    let s = run_cmd(&opts(), cmd, corpus);
    let t = s.total();
    assert_eq!(t.rust_panic, 0, "{cmd}: Rust panics: {:?}", s.panic_samples);
    assert_eq!(t.divergences, 0, "{cmd}: {:?}", s.divergence_samples);
    assert!(t.cases > 0, "{cmd}: no cases ran");
    for (fam, st) in &s.fam {
        let translated = match fam.as_str() {
            "json" => cjson_core::Family::Json.translated(),
            "print" => cjson_core::Family::Print.translated(),
            _ => true,
        };
        if !translated {
            assert_eq!(
                st.compared, 0,
                "{cmd}/{fam}: untranslated family was compared"
            );
            assert_eq!(
                st.unsupported,
                st.cases - st.c_crash - st.c_timeout,
                "{cmd}/{fam}: every completed case must be unsupported"
            );
        }
    }
}

#[test]
fn corpus() {
    check("corpus");
}

#[test]
fn gen() {
    check("gen");
}
