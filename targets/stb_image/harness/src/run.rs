//! stb_image comparison hooks for the generic differential runner (`verimun_diff::run::Runner`): subjects, statistics
//! buckets, which cases are compared, and the JPEG reference build (SSE2 vs scalar C, rule 10). The classification
//! flow itself (bookkeeping, uninitialised-memory exclusion, crash signatures, repros) is generic.

use crate::compare::{compare, is_cb_prefix_quirk};
use crate::oracle::Kind;
use crate::plugin::StbImage;
use crate::protocol::*;
use verimun_diff::Skip;

pub use verimun_diff::run::FAIL_FAST;
pub use verimun_diff::stats::{FamStats, Stats};

/// One thread's complete set of workers.
pub type Runner = verimun_diff::run::Runner<StbImage>;
/// The side compared against the C.
pub type Subj = verimun_diff::run::Subj<StbImage>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SubjectKind {
    Core,
    Shim,
    C2rust,
}

pub const FAMILY_NAMES: [&str; 11] = [
    "png", "bmp", "gif", "psd", "pic", "jpeg", "pnm", "hdr", "tga", "unknown", "?",
];

pub fn family_name(f: u8) -> &'static str {
    FAMILY_NAMES[(f as usize).min(10)]
}

/// Wire family codes (the index into [`FAMILY_NAMES`]) and the core's `Family` for each, in code order.
pub const FAMILIES: [stb_image_core::Family; 10] = {
    use stb_image_core::Family::*;
    [Png, Bmp, Gif, Psd, Pic, Jpeg, Pnm, Hdr, Tga, Unknown]
};

/// Families whose decoder is translated: derived from `stb_image_core::Family::translated`, so the harness cannot
/// drift from the core. Codes outside the table (255 = unknown to the C) are not translated.
pub fn translated(f: u8) -> bool {
    FAMILIES.get(f as usize).is_some_and(|fam| fam.translated())
}

/// The primary C oracle (`SB_ORACLE` selects a scalar build instead of the default SSE2 sanitized one).
pub(crate) fn primary_oracle() -> Kind {
    match std::env::var("SB_ORACLE").as_deref() {
        Ok("nosimd") => Kind::NoSimdAsan,
        Ok("release_nosimd") => Kind::ReleaseNoSimd,
        _ => Kind::AsanZero,
    }
}

/// The JPEG decoder has an SSE2 and a scalar path in the C. Rule 10: the Rust must match the scalar C; the SSE2
/// differences are counted (`simd_diff`) and documented. Returns the reference outcome and whether it came from
/// the scalar build.
pub(crate) fn reference(r: &mut Runner, req: &Request, c_sse: Result3) -> (Result3, bool) {
    let is_jpeg = match &c_sse {
        Result3::Ok(o) => o.family == 5,
        _ => true, // a crash/timeout: the family is unknown, try the scalar build too
    };
    if !is_jpeg || req.op == OP_ZLIB || req.op == OP_ZLIB_BUF {
        return (c_sse, false);
    }
    // A5: under SB_ORACLE=release_nosimd the scalar reference is the -O2 -fwrapv build, so UB inputs
    // (which the sanitized scalar build aborts on) are compared instead of being excluded.
    let k = if std::env::var("SB_ORACLE").as_deref() == Ok("release_nosimd") {
        Kind::ReleaseNoSimd
    } else {
        Kind::NoSimdAsan
    };
    let Some(w) = r.aux_worker("n", k) else {
        return (c_sse, false);
    };
    let c_scalar = w.run(req);
    match (&c_sse, &c_scalar) {
        (Result3::Ok(a), Result3::Ok(b)) => {
            if a.family == 5 {
                r.stats.bump("jpeg_c_compared_sse2_vs_scalar", 1);
                if !compare(a, b, true).is_empty() {
                    r.stats.bump("jpeg_c_sse2_differs_from_scalar", 1);
                }
            }
        }
        (Result3::Ok(a), _) if a.family == 5 => {
            r.stats.bump("jpeg_c_scalar_crash_where_sse2_ok", 1);
        }
        (Result3::Crash(_), Result3::Ok(_)) => {
            r.stats.bump("jpeg_c_sse2_crash_where_scalar_ok", 1);
        }
        _ => {}
    }
    match (&c_sse, &c_scalar) {
        // not a JPEG input: keep the primary oracle's answer
        (Result3::Ok(a), _) if a.family != 5 => (c_sse, false),
        (Result3::Crash(_), Result3::Crash(_)) | (Result3::Timeout, Result3::Timeout) => {
            (c_scalar, true)
        }
        (Result3::Crash(_), Result3::Ok(b)) if b.family != 5 => (c_sse, false),
        _ => (c_scalar, true),
    }
}

/// The pattern-initialised twin of the reference build: (worker slot, kind).
pub(crate) fn pattern_worker(scalar_ref: bool) -> (&'static str, Kind) {
    if scalar_ref {
        ("q", Kind::NoSimdPattern)
    } else {
        ("p", Kind::AsanPattern)
    }
}

/// The sanitizer stopped the C (UB). For a JPEG input also run the plain scalar -O2 build: where it completes, the
/// Rust result must equal what a normal (wrapping) build produces.
pub(crate) fn on_c_crash(r: &mut Runner, req: &Request, ro: &Outcome, scalar_ref: bool) {
    if !scalar_ref {
        return;
    }
    let Some(w) = r.aux_worker("r", Kind::ReleaseNoSimd) else {
        return;
    };
    if let Result3::Ok(plain) = w.run(req) {
        if plain.family == 5 {
            let d = compare(&plain, ro, false);
            let key = if d.is_empty() {
                "ub_crash_rust_equals_plain_scalar_build"
            } else {
                "ub_crash_rust_differs_from_plain_scalar_build"
            };
            r.stats.bump(key, 1);
            if !d.is_empty() {
                let file = r.save_repro(req, "ubdiff_jpeg");
                if r.stats.divergence_samples.len() < 200 {
                    r.stats.divergence_samples.push(format!(
                        "jpeg(ub vs plain scalar -O2) | {} | file={} | {}",
                        req.describe(),
                        file,
                        d.join("; ")
                    ));
                }
                r.stats.fam.entry("jpeg".into()).or_default().divergences += 1;
            }
        }
    }
}

fn is_internal(req: &Request) -> bool {
    req.op >= OP_HELPER
}

fn is_zlib(req: &Request) -> bool {
    req.op == OP_ZLIB || req.op == OP_ZLIB_BUF || is_internal(req)
}

/// header-only queries are implemented for every family (info.rs / formats.rs), so they are compared for all
fn is_query(req: &Request) -> bool {
    (OP_INFO..=OP_ISHDR).contains(&req.op)
}

/// Statistics bucket: `internal`, `zlib`, the detected family, or `?` when the C crashed/timed out.
pub(crate) fn bucket(req: &Request, c: &Result3) -> String {
    match c {
        _ if is_internal(req) => "internal".to_string(),
        _ if is_zlib(req) => "zlib".to_string(),
        Result3::Ok(o) => family_name(o.family).to_string(),
        _ => "?".to_string(),
    }
}

/// Loads of untranslated families are not compared; neither is a callback-mode prefix that took an untranslated
/// loader (see [`is_cb_prefix_quirk`]).
pub(crate) fn pre_compare(req: &Request, co: &Outcome, ro: &Outcome) -> Skip {
    let query = is_query(req);
    if !is_zlib(req) && !query && !translated(co.family) {
        return Skip::Unsupported;
    }
    // A12: a load whose C loader is an untranslated format is not a translated result, even when it
    // succeeded. The loader identity is a separate, never-compared byte for exactly this reason.
    // A12: only a load that the C actually completed, through an untranslated loader, is a skip.
    // A failed load (null_result) or no loader at all (9) is a normal comparison outcome, unchanged
    // from pre-A12 behaviour - treating those as skips silently dropped 1,484 PNG comparisons in
    // the 100k smoke.
    if matches!(req.op, OP_LOAD8 | OP_LOAD16 | OP_LOADF)
        && !co.null_result
        && co.loader_family <= 8
        && !translated(co.loader_family)
    {
        return Skip::UnsupportedCounted("loader_took_untranslated_format");
    }
    if !query
        && is_cb_prefix_quirk(req, &[], co, ro)
        && ro.reason.as_deref() == Some(&b"not translated"[..])
    {
        return Skip::UnsupportedCounted("cb_prefix_took_untranslated_loader");
    }
    Skip::No
}

pub(crate) fn post_compare(
    req: &Request,
    d: &[String],
    co: &Outcome,
    ro: &Outcome,
) -> Option<&'static str> {
    is_cb_prefix_quirk(req, d, co, ro).then_some("cb_prefix_took_untranslated_loader")
}

/// The C failure reason, `<fail, no reason>` or `<success>`.
pub(crate) fn reason_key(req: &Request, co: &Outcome) -> String {
    if let (true, Some(r)) = (
        co.null_result || (co.ret == 0 && req.op >= OP_INFO && req.op <= OP_ISHDR),
        co.reason.as_ref(),
    ) {
        String::from_utf8_lossy(r).to_string()
    } else if co.null_result {
        "<fail, no reason>".to_string()
    } else {
        "<success>".to_string()
    }
}

/// What the Rust returned where the C crashed.
pub(crate) fn describe_clean(req: &Request, ro: &Outcome) -> String {
    if ro.null_result || (ro.ret == 0 && req.op >= OP_INFO && req.op <= OP_ISHDR) {
        format!(
            "clean error: {}",
            ro.reason
                .as_ref()
                .map(|v| String::from_utf8_lossy(v).to_string())
                .unwrap_or("NULL".into())
        )
    } else {
        format!("clean result: {}x{}x{}", ro.x, ro.y, ro.comp)
    }
}

#[cfg(test)]
mod a12_tests {
    use super::*;

    fn out(family: u8, loader_family: u8, null_result: bool) -> Outcome {
        Outcome {
            family,
            loader_family,
            x: SENT,
            y: SENT,
            comp: SENT,
            ret: 0,
            null_result,
            reason: None,
            src_pos: -1,
            data: vec![],
        }
    }

    #[test]
    fn successful_untranslated_loader_is_a_counted_skip() {
        let req = Request::new(OP_LOADF, vec![0u8; 4]);
        match pre_compare(&req, &out(5, 8, false), &out(9, 255, true)) {
            Skip::UnsupportedCounted("loader_took_untranslated_format") => {}
            _ => panic!("expected the A12 counted skip for a successful TGA load"),
        }
    }

    #[test]
    fn failed_load_and_no_loader_are_not_skipped() {
        let req = Request::new(OP_LOAD8, vec![0u8; 4]);
        match pre_compare(&req, &out(0, 8, true), &out(0, 255, true)) {
            Skip::No => {}
            _ => panic!("a failed load must not be skipped by A12"),
        }
        match pre_compare(&req, &out(0, 9, false), &out(0, 255, false)) {
            Skip::No => {}
            _ => panic!("no loader at all (9) must not be skipped by A12"),
        }
    }
}
