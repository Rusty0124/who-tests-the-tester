//! Field-by-field comparison of two outcomes.

use crate::protocol::*;

/// Returns the list of differing fields (empty = identical).
pub fn compare(c: &Outcome, r: &Outcome, check_family: bool) -> Vec<String> {
    let mut d = vec![];
    if check_family && c.family != r.family && c.family != 255 && r.family != 255 {
        d.push(format!("family c={} rust={}", c.family, r.family));
    }
    if c.null_result != r.null_result {
        d.push(format!(
            "null_result c={} rust={}",
            c.null_result, r.null_result
        ));
    }
    for (n, a, b) in [
        ("x", c.x, r.x),
        ("y", c.y, r.y),
        ("comp", c.comp, r.comp),
        ("ret", c.ret, r.ret),
    ] {
        if a != b {
            d.push(format!("{n} c={a} rust={b}"));
        }
    }
    if c.reason != r.reason {
        let f = |o: &Option<Vec<u8>>| o.as_ref().map(|v| String::from_utf8_lossy(v).to_string());
        d.push(format!(
            "failure_reason c={:?} rust={:?}",
            f(&c.reason),
            f(&r.reason)
        ));
    }
    if c.src_pos != r.src_pos {
        d.push(format!("src_pos c={} rust={}", c.src_pos, r.src_pos));
    }
    if c.data != r.data {
        let first = c.data.iter().zip(r.data.iter()).position(|(a, b)| a != b);
        d.push(format!(
            "pixels len c={} rust={} first_diff={:?} hash c={:016x} rust={:016x}",
            c.data.len(),
            r.data.len(),
            first,
            fnv(&c.data),
            fnv(&r.data)
        ));
    }
    d
}

/// Fail-closed handling of C results that depend on uninitialised memory: the generic rule
/// (`verimun_diff::compare::compare_outside_uninit`) applied with [`compare`].
///
/// `zero` is the C result with zero-initialised memory (the primary oracle), `pattern` the same C build with
/// pattern-initialised memory. Where the two disagree, the C value is unspecified, so those pixel bytes (and only
/// those) are excluded from the comparison with `rust`. Every other byte and every scalar field (dimensions, return
/// value, failure reason, `src_pos`, pixel count) must still equal the zero-initialised C result. Returns the
/// remaining differences (empty = the divergence is entirely explained by uninitialised C memory) and the number of
/// excluded bytes. If the pixel buffers differ in length there is no positional evidence, nothing is excluded.
pub fn compare_outside_uninit(
    zero: &Outcome,
    pattern: &Outcome,
    rust: &Outcome,
    check_family: bool,
) -> (Vec<String>, u64) {
    verimun_diff::compare::compare_outside_uninit(zero, pattern, rust, |a, b| {
        compare(a, b, check_family)
    })
}

/// Callback-mode quirk: `stbi__rewind` only returns to the start of the *buffer*, so with tiny read sizes an earlier
/// format's `*_test` can fire on a prefix of a JPEG and the C then runs that (untranslated) loader. The Rust core makes
/// the same family choice and answers "not translated" (for `loadf`, which overwrites the reason with "unknown image
/// type", only `src_pos` differs and the same request as `load8` is asked again). Such a case is not a JPEG/PNG result;
/// callers count it instead of comparing it. `d` is the result of [`compare`].
pub fn is_cb_prefix_quirk(req: &Request, d: &[String], co: &Outcome, ro: &Outcome) -> bool {
    use crate::subject::run_core;
    let not_translated =
        |o: &Outcome| o.null_result && o.reason.as_deref() == Some(&b"not translated"[..]);
    if req.mode != MODE_CB || req.op > OP_LOADF {
        return false;
    }
    if not_translated(ro) {
        return true;
    }
    if req.op == OP_LOADF
        && d.len() == 1
        && d[0].starts_with("src_pos")
        && co.null_result
        && ro.null_result
    {
        let mut q = req.clone();
        q.op = OP_LOAD8;
        if let Result3::Ok(r8) = run_core(&q) {
            return not_translated(&r8);
        }
    }
    false
}
