//! cJSON comparison hooks for the generic differential runner (`verimun_diff::run::Runner`): subjects, statistics
//! buckets, which cases are compared, and the reference build (the -O2 equivalence build, cross-checked against the
//! sanitized primary oracle). The classification flow itself is generic.

use crate::compare::compare;
use crate::oracle::Kind;
use crate::plugin::CJson;
use crate::protocol::*;
use verimun_diff::Skip;
use cjson_core::{Family, NOT_TRANSLATED};

pub use verimun_diff::run::FAIL_FAST;
pub use verimun_diff::stats::{FamStats, Stats};

/// One thread's complete set of workers.
pub type Runner = verimun_diff::run::Runner<CJson>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SubjectKind {
    Core,
    Shim,
}

/// The pre-registered family a request exercises.
pub fn family_of(req: &Request) -> Family {
    if req.op == OP_PARSE {
        Family::Json
    } else {
        Family::Print
    }
}

pub fn family_name(f: Family) -> &'static str {
    match f {
        Family::Json => "json",
        Family::Print => "print",
    }
}

/// The reference result is the pre-registered equivalence build (`clang -O2 -g`); the sanitized primary oracle is
/// the cross-check. Disagreements are counted, and a sanitizer crash stays a C crash (it carries the diagnosis).
pub(crate) fn reference(r: &mut Runner, req: &Request, asan: Result3) -> (Result3, ()) {
    let Some(w) = r.aux_worker("r", Kind::Release) else {
        return (asan, ());
    };
    let rel = w.run(req);
    match (&asan, &rel) {
        (Result3::Ok(a), Result3::Ok(b)) => {
            if !compare(a, b).is_empty() {
                r.stats.bump("c_asan_differs_from_release", 1);
            }
            (rel, ())
        }
        (Result3::Ok(_), _) => {
            r.stats.bump("c_release_crash_where_asan_ok", 1);
            (rel, ())
        }
        (_, Result3::Ok(_)) => {
            r.stats.bump("c_asan_crash_where_release_ok", 1);
            (asan, ())
        }
        _ => (asan, ()),
    }
}

/// Statistics bucket: the family the request exercises.
pub(crate) fn bucket(req: &Request, _c: &Result3) -> String {
    family_name(family_of(req)).to_string()
}

/// Requests of an untranslated family that the Rust answered with "not translated" are counted as unsupported. Any
/// other Rust answer for an untranslated family, and every answer for a translated one, is compared (fail closed).
pub(crate) fn pre_compare(req: &Request, _co: &Outcome, ro: &Outcome) -> Skip {
    if !family_of(req).translated() && ro.reason.as_deref() == Some(NOT_TRANSLATED.as_bytes()) {
        return Skip::Unsupported;
    }
    Skip::No
}

/// `<parse failed>`, `<print failed>` or `<success>`.
pub(crate) fn reason_key(_req: &Request, co: &Outcome) -> String {
    if co.ret == 0 {
        "<parse failed>".to_string()
    } else if co.null_result {
        "<print failed>".to_string()
    } else {
        "<success>".to_string()
    }
}

/// What the Rust returned where the C crashed.
pub(crate) fn describe_clean(_req: &Request, ro: &Outcome) -> String {
    match &ro.reason {
        Some(r) => format!("clean error: {}", String::from_utf8_lossy(r)),
        None if ro.null_result => format!("clean NULL, end_off={}", ro.end_off),
        None => format!("clean result: {} bytes", ro.out.len()),
    }
}
