//! The Rust subject: runs a [`Request`] through the translated core and reports an [`Outcome`].

use crate::protocol::*;
use crate::run::family_of;
use cjson_core::tree::Item;
use cjson_core::{Family, NOT_TRANSLATED};
use verimun_diff::subject::{catch_panic, with_time_limit};

/// What every subject answers for a request whose family is not translated: a NULL result with the reason
/// "not translated". The runner counts it as unsupported, never as a pass (see `run::pre_compare`).
pub fn not_translated() -> Outcome {
    Outcome {
        ret: 0,
        null_result: true,
        end_off: -1,
        reason: Some(NOT_TRANSLATED.as_bytes().to_vec()),
        out: vec![],
    }
}

/// `oracle/worker_core.h` `out_str`: present flag, `strlen`, bytes (the C string ends at its first NUL).
fn dump_str(s: &Option<Vec<u8>>, out: &mut Vec<u8>) {
    let s = s
        .as_deref()
        .map(|s| s.split(|&c| c == 0).next().unwrap_or(&[]));
    out.push(s.is_some() as u8);
    let s = s.unwrap_or(&[]);
    out.extend_from_slice(&(s.len() as u32).to_le_bytes());
    out.extend_from_slice(s);
}

/// `oracle/worker_core.h` `dump`: the DOM in pre-order, byte-for-byte the C worker's format.
pub fn dump(it: &Item, out: &mut Vec<u8>) {
    out.extend_from_slice(&it.item_type.to_le_bytes());
    dump_str(&it.string, out);
    dump_str(&it.valuestring, out);
    out.extend_from_slice(&it.valueint.to_le_bytes());
    out.extend_from_slice(&it.valuedouble.to_le_bytes());
    out.extend_from_slice(&(it.children.len() as u32).to_le_bytes());
    for c in &it.children {
        dump(c, out);
    }
}

/// `OP_PARSE` on the core, whatever the family's status: `None` if the input reached an untranslated function.
pub fn parse_outcome(req: &Request) -> Option<Outcome> {
    let r =
        cjson_core::parse_with_length_opts(&req.data, req.flags & FLAG_REQUIRE_NULL != 0).ok()?;
    Some(match r {
        Ok(p) => {
            let mut out = vec![];
            dump(&p.item, &mut out);
            Outcome {
                ret: 1,
                null_result: false,
                end_off: p.end as i64,
                reason: None,
                out,
            }
        }
        Err(e) => Outcome {
            ret: 0,
            null_result: true,
            end_off: e.position as i64,
            reason: None,
            out: vec![],
        },
    })
}

fn run(req: &Request) -> Outcome {
    if !family_of(req).translated() {
        return not_translated();
    }
    match family_of(req) {
        // a NotTranslated answer here is compared, and diverges (fail closed)
        Family::Json => parse_outcome(req).unwrap_or_else(not_translated),
        // fail closed: a family marked translated without a subject adapter is a harness bug, reported as a panic
        Family::Print => panic!(
            "{:?} is marked translated but the subject has no adapter",
            family_of(req)
        ),
    }
}

/// Runs one request on the in-process core: panics become `rust-panic` crashes, hangs (> 60 s) timeouts.
pub fn run_core(req: &Request) -> Result3 {
    let req = req.clone();
    with_time_limit(60, 256 << 20, move || catch_panic(|| run(&req)))
}
