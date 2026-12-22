//! Differential check of the translated part of the `json` family while the family is incomplete (so the generic
//! runner still counts every `OP_PARSE` case as unsupported, see `diff_smoke.rs`).
//!
//! Every input goes through `subject::parse_outcome`. If the core answers (the input never reached an untranslated
//! function), the answer is compared field by field with the -O2 equivalence build AND the sanitized C; a sanitizer
//! crash fails the test. Inputs that reach an untranslated function are counted and skipped, never compared.
//! `CJ_SLICE_CASES` (default 20,000) sets the number of generated cases per generator; `CJ_SLICE_SEED` the seed.
use cjh::compare::compare;
use cjh::corpus::load_corpus;
use cjh::gen;
use cjh::oracle::{Kind, Worker};
use cjh::protocol::*;
use cjh::rng::Rng;

/// Inputs aimed at the translated code: literals, numbers, whitespace (NUL included), the BOM, trailing data.
fn targeted(rng: &mut Rng) -> Vec<u8> {
    const PIECES: [&[u8]; 16] = [
        b"null",
        b"true",
        b"false",
        b"nul",
        b"tru",
        b"\xEF\xBB\xBF",
        b"\xEF\xBB",
        b" ",
        b"\t\r\n",
        b"\0",
        b"\x01",
        b"x",
        b"]",
        b"\"",
        b"[",
        b"{",
    ];
    let mut v = vec![];
    for _ in 0..rng.range(0, 4) {
        if rng.chance(1, 2) {
            v.extend_from_slice(rng.pick(&PIECES));
        } else {
            for _ in 0..rng.range(1, 30) {
                v.push(*rng.pick(b"0123456789+-.eE"));
            }
        }
    }
    v
}

#[derive(Default, Debug)]
struct Counts {
    compared: u64,
    compared_ok: u64,
    skipped: u64,
}

fn check(
    name: &str,
    inputs: impl Iterator<Item = Vec<u8>>,
    rel: &mut Worker,
    asan: &mut Worker,
) -> Counts {
    let mut n = Counts::default();
    for data in inputs {
        let mut nul = data.clone();
        nul.push(0);
        for d in [data, nul] {
            for flags in [0, FLAG_REQUIRE_NULL] {
                let req = Request {
                    flags,
                    ..Request::new(OP_PARSE, d.clone())
                };
                let Some(r) = cjh::subject::parse_outcome(&req) else {
                    n.skipped += 1;
                    continue;
                };
                for w in [&mut *rel, &mut *asan] {
                    let Result3::Ok(c) = w.run(&req) else {
                        panic!("{name}: C worker crashed/timed out on {:?}", req.data);
                    };
                    let diffs = compare(&c, &r);
                    assert!(
                        diffs.is_empty(),
                        "{name}: {} on {:?}: {diffs:?}",
                        req.describe(),
                        req.data
                    );
                }
                n.compared += 1;
                if r.ret == 1 {
                    n.compared_ok += 1;
                }
            }
        }
    }
    eprintln!("parse_slice {name}: {n:?}");
    n
}

#[test]
fn translated_parse_path_matches_c() {
    let cases: usize = std::env::var("CJ_SLICE_CASES")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(20_000);
    let seed: u64 = std::env::var("CJ_SLICE_SEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(12345);
    eprintln!("parse_slice cases={cases} seed={seed}");
    let mut rel = Worker::new(Kind::Release, "slice-r").expect("release worker");
    let mut asan = Worker::new(Kind::AsanZero, "slice-a").expect("asan worker");
    let corpus = load_corpus();
    assert!(corpus.len() >= 20, "corpus not found");

    let truncs = corpus
        .iter()
        .flat_map(|it| (0..=it.data.len().min(64)).map(|k| it.data[..k].to_vec()));
    let mut rng = Rng::new(seed);
    let t: Vec<_> = (0..cases).map(|_| targeted(&mut rng)).collect();
    let docs: Vec<_> = (0..cases).map(|_| gen::document(&mut rng)).collect();
    let muts: Vec<_> = (0..cases)
        .map(|i| gen::mutate(&mut rng, &t[i % t.len().max(1)]))
        .collect();

    let all = [
        check(
            "corpus",
            corpus.iter().map(|it| it.data.clone()),
            &mut rel,
            &mut asan,
        ),
        check("corpus-truncations", truncs, &mut rel, &mut asan),
        check("targeted", t.into_iter(), &mut rel, &mut asan),
        check("gen-documents", docs.into_iter(), &mut rel, &mut asan),
        check("mutated-targeted", muts.into_iter(), &mut rel, &mut asan),
    ];
    let compared: u64 = all.iter().map(|c| c.compared).sum();
    let ok: u64 = all.iter().map(|c| c.compared_ok).sum();
    let skipped: u64 = all.iter().map(|c| c.skipped).sum();
    eprintln!("parse_slice TOTAL compared={compared} (successful parses {ok}) skipped_not_translated={skipped} divergences=0");
    // the check is vacuous if nothing reaches the translated code
    assert!(ok > 0 && compared > ok, "compared={compared} ok={ok}");
}
