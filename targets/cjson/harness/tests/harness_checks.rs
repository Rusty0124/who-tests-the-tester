//! Checks of the harness itself: the C workers answer, and the "not translated" answer is never accepted for a
//! translated family.
use cjh::protocol::*;
use verimun_diff::Skip;

#[test]
fn c_worker_parses_and_prints() {
    let mut w = cjh::oracle::Worker::new(cjh::oracle::Kind::AsanZero, "hc").expect("worker");
    let cjh::protocol::Result3::Ok(o) = w.run(&Request::new(
        OP_PRINT,
        b" {\"a\" : [1, 2.5, \"x\"]} ".to_vec(),
    )) else {
        panic!("C worker failed");
    };
    assert_eq!((o.ret, o.null_result), (1, false));
    assert_eq!(o.out, b"{\"a\":[1,2.5,\"x\"]}");
    assert_eq!(o.end_off, 22);
    let cjh::protocol::Result3::Ok(e) = w.run(&Request::new(OP_PARSE, b"[1,]".to_vec())) else {
        panic!("C worker failed");
    };
    assert_eq!((e.ret, e.null_result, e.end_off), (0, true, 3));
}

#[test]
fn not_translated_is_unsupported_only_for_untranslated_families() {
    let nt = cjh::subject::not_translated();
    for op in [OP_PARSE, OP_PRINT, OP_PRINT_FMT, OP_PRINT_BUFFERED] {
        let rq = Request::new(op, b"{}".to_vec());
        let fam = cjh::run::family_of(&rq);
        let skip = <cjh::plugin::CJson as verimun_diff::Target>::pre_compare(&rq, &nt, &nt);
        let want = if fam.translated() {
            Skip::No
        } else {
            Skip::Unsupported
        };
        assert_eq!(skip, want, "{fam:?}");
        // a real answer for an untranslated family is compared, not skipped (fail closed)
        let mut real = nt.clone();
        real.reason = None;
        assert_eq!(
            <cjh::plugin::CJson as verimun_diff::Target>::pre_compare(&rq, &nt, &real),
            Skip::No
        );
    }
}
