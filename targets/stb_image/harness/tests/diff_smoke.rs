//! `cargo test` differential smoke run: the Rust core against the sanitized C on the whole corpus, a truncation sweep,
//! zlib streams and generated/mutated PNGs. This is the test suite cargo-mutants uses to judge harness strength.
use sbh::corpus::load_corpus;
use sbh::driver::{run_cmd, Opts};
use sbh::run::SubjectKind;
use std::sync::Arc;

fn opts() -> Opts {
    Opts {
        subject: SubjectKind::Core,
        cases: 30_000,
        seed: 12345,
        threads: 4,
        label: "test".into(),
        pattern_every: 0,
    }
}

fn check(cmd: &str, min_compared: u64) {
    check_cases(cmd, min_compared, opts().cases)
}

fn check_cases(cmd: &str, min_compared: u64, cases: u64) {
    sbh::run::FAIL_FAST.store(true, std::sync::atomic::Ordering::Relaxed);
    let corpus = Arc::new(load_corpus());
    assert!(corpus.len() > 250, "corpus not found");
    let s = run_cmd(&Opts { cases, ..opts() }, cmd, corpus);
    let t = s.total();
    assert_eq!(t.rust_panic, 0, "{cmd}: Rust panics: {:?}", s.panic_samples);
    assert_eq!(
        t.divergences,
        0,
        "{cmd}: divergences: {:?}",
        s.divergence_samples.iter().take(3).collect::<Vec<_>>()
    );
    assert!(
        t.compared >= min_compared,
        "{cmd}: only {} comparisons",
        t.compared
    );
}

#[test]
fn corpus_matches_c() {
    check("corpus", 20_000);
}

#[test]
fn truncations_match_c() {
    // every 40th prefix of each JPEG file (the evidence runs sweep every prefix)
    std::env::set_var("SB_TRUNC_JPEG_STEP", "40");
    check("trunc", 100_000);
}

#[test]
fn zlib_streams_match_c() {
    check("zlib", 1_000);
}

#[test]
fn generated_and_mutated_pngs_match_c() {
    check("gen", 20_000);
}

// ---- internal-function and boundary differentials (Task C): the C side is `special_op` in oracle/worker_core.h ----

#[test]
fn size_helpers_match_c() {
    check("helpers", 100_000);
}

#[test]
fn ctx_primitives_match_c() {
    check("ctx", 9_000);
}

#[test]
fn convert_format_matches_c() {
    check("convert", 300);
}

#[test]
fn hdr_ldr_conversion_matches_c() {
    check("hdr", 8_000);
}

#[test]
fn boundary_dimensions_match_c() {
    check("dims", 400);
}

#[test]
fn zlib_block_alignment_and_exact_fit_match_c() {
    check("zlib2", 9_000);
}

#[test]
fn all_family_headers_match_c() {
    check("headers", 14_000);
}

/// A6f step 1: the fixed header vectors (the A6c triage set, whose C outcomes are in
/// `proposals/a6c_vectors_c_oracle.txt`, plus the EQUIV_SPOTCHECK JPEG kill vector) against the C.
/// 46 vectors x {info, is16, is_hdr} x {mem, cb [], cb [1], cb [7]} = 552 requests, plus the JPEG vector in the one
/// configuration that can observe `jpeg.rs:98:21` (a load: `build_fast_ac` is invisible during a header scan) = 556.
#[test]
fn header_fixed_vectors_match_c() {
    check("header_fixed", 556);
}

/// A6d G-A: every prefix (step 1) of the smallest corpus JPEGs. The evidence runs sweep every prefix of every JPEG;
/// the whole corpus at step 1 is far too expensive for the mutation profile, so this is the capped subset the A6d
/// proposal allows ("a dedicated small-corpus JPEG prefix test with step 1").
#[test]
fn jpeg_prefixes_match_c() {
    check("jpegprefix", 70_000);
}
/// JPEG: generated and mutated JPEGs against the scalar (`STBI_NO_SIMD`) sanitized C (rule 10); every Rust decode runs
/// under the harness' hard per-case time limit, so a hang fails the test instead of stalling it.
#[test]
fn generated_and_mutated_jpegs_match_scalar_c() {
    check_cases("genjpeg", 3_000, 4_500);
}
