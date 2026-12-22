//! Tests of the harness itself (fail-closed behaviour), as opposed to `diff_smoke.rs` which tests the Rust core.
use sbh::compare::{compare, compare_outside_uninit};
use sbh::driver::{join_all, parallel, Opts};
use sbh::protocol::Outcome;
use sbh::run::{translated, SubjectKind, FAMILIES, FAMILY_NAMES};

fn outcome(data: Vec<u8>) -> Outcome {
    Outcome {
        family: 0,
        loader_family: 255,
        x: 2,
        y: 2,
        comp: 1,
        ret: 0,
        null_result: false,
        reason: None,
        src_pos: -1,
        data,
    }
}

#[test]
#[should_panic(expected = "boom from worker")]
fn panicking_worker_thread_fails_the_run() {
    let h = std::thread::spawn(|| panic!("boom from worker"));
    join_all(vec![h]);
}

#[test]
fn join_all_accepts_clean_threads() {
    join_all(vec![std::thread::spawn(|| {}), std::thread::spawn(|| {})]);
}

#[test]
#[should_panic(expected = "worker thread(s) panicked")]
fn panic_inside_driver_parallel_fails_the_run() {
    let o = Opts {
        subject: SubjectKind::Core,
        cases: 1,
        seed: 1,
        threads: 2,
        label: "test_panic".into(),
        pattern_every: 0,
    };
    parallel(&o, "panic", |t, _r| {
        if t == 1 {
            panic!("deliberate worker panic");
        }
    });
}

#[test]
fn translated_matches_core_family_table() {
    assert_eq!(FAMILIES.len(), FAMILY_NAMES.len() - 1);
    for (code, fam) in FAMILIES.iter().enumerate() {
        assert_eq!(
            FAMILY_NAMES[code],
            fam.name(),
            "wire family code {code} names a different family in the core"
        );
        assert_eq!(
            translated(code as u8),
            fam.translated(),
            "family {}",
            fam.name()
        );
    }
    assert!(!translated(255));
    assert!(
        translated(0) && translated(5),
        "png and jpeg are translated"
    );
}

/// C bytes that differ between the zero- and pattern-initialised builds are excluded; nothing else is.
#[test]
fn uninit_exclusion_is_limited_to_the_uninitialised_bytes() {
    let zero = outcome(vec![10, 0, 30, 40]);
    let pattern = outcome(vec![10, 0xAA, 30, 40]); // byte 1 depends on uninitialised memory

    // Rust differs from C only on the uninitialised byte: explained, one byte excluded
    let rust = outcome(vec![10, 99, 30, 40]);
    assert!(!compare(&zero, &rust, true).is_empty());
    let (rest, masked) = compare_outside_uninit(&zero, &pattern, &rust, true);
    assert!(rest.is_empty(), "{rest:?}");
    assert_eq!(masked, 1);

    // a deliberately wrong Rust byte elsewhere is still caught
    let wrong = outcome(vec![11, 99, 30, 40]);
    let (rest, _) = compare_outside_uninit(&zero, &pattern, &wrong, true);
    assert!(rest.iter().any(|d| d.starts_with("pixels")), "{rest:?}");

    // a wrong scalar field is still caught
    let mut wrong = outcome(vec![10, 99, 30, 40]);
    wrong.x = 3;
    let (rest, _) = compare_outside_uninit(&zero, &pattern, &wrong, true);
    assert!(rest.iter().any(|d| d.starts_with("x ")), "{rest:?}");

    // a wrong pixel count is still caught (no positional evidence, nothing is excluded)
    let short = outcome(vec![10, 99, 30]);
    let (rest, masked) = compare_outside_uninit(&zero, &pattern, &short, true);
    assert!(!rest.is_empty());
    assert_eq!(masked, 0);
}

/// A8 INVALID regression (2026-10-19): every reply writer must carry the same payload layout.
/// A writer that omits the loader_family byte shifts every field, which is exactly how run 6 recorded
/// 2,473 mutants as "caught" with zero comparisons. Internal ops must decode as family 255 with x/y/comp
/// still SENT; load-and-query ops must decode a plausible family, never shifted garbage.
#[test]
fn every_op_reply_decodes_without_a_byte_shift() {
    use sbh::oracle::{Kind, Worker};
    use sbh::protocol::*;

    let mut w = Worker::new(Kind::AsanZero, "framing").expect("spawn the C worker");

    for op in [OP_HELPER, OP_CTX, OP_CONVFMT, OP_H2L] {
        let rq = Request::new(op, vec![0u8; 16]);
        match w.run(&rq) {
            Result3::Ok(o) => {
                assert_eq!(
                    o.family, 255,
                    "op {op}: internal reply did not decode as family 255"
                );
                assert_eq!(o.x, SENT, "op {op}: x shifted by a payload byte");
                assert_eq!(o.y, SENT, "op {op}: y shifted by a payload byte");
                assert_eq!(o.comp, SENT, "op {op}: comp shifted by a payload byte");
            }
            _ => panic!("op {op}: expected a decoded reply"),
        }
    }

    for op in [OP_LOAD8, OP_INFO, OP_IS16, OP_ISHDR] {
        let rq = Request::new(op, b"not an image".to_vec());
        match w.run(&rq) {
            Result3::Ok(o) => assert!(o.family <= 9, "op {op}: family {} looks shifted", o.family),
            _ => panic!("op {op}: expected a decoded reply"),
        }
    }
}
