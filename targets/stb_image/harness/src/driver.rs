//! stb_image case generators (the `sbdiff` commands), registered with the generic driver (`verimun_diff::driver`); shared
//! by the `sbdiff` binary and the cargo tests (`cargo test` smoke run used by cargo-mutants).
use crate::cases::*;
use crate::corpus::Item;
use crate::internal;
use crate::jpeggen;
use crate::plugin::StbImage;
use crate::pnggen;
use crate::protocol::*;
use crate::rng::Rng;
use crate::run::*;
use verimun_diff::driver::{all_subjects, Command};
use std::sync::Arc;

pub use verimun_diff::driver::join_all;

pub type Opts = verimun_diff::driver::Opts<SubjectKind>;
type Job = verimun_diff::driver::Job<StbImage>;

/// Run `work` (each thread produces its share of requests lazily) on `threads` runners.
pub fn parallel<F>(a: &Opts, cmd: &str, work: F) -> Stats
where
    F: Fn(usize, &mut Runner) + Send + Sync + 'static,
{
    verimun_diff::driver::parallel::<StbImage, F>(a, cmd, work)
}

/// Run one of the commands in [`COMMANDS`]; an unknown command exits with status 2.
pub fn run_cmd(a: &Opts, cmd: &str, corpus: Arc<Vec<Item>>) -> Stats {
    verimun_diff::driver::run_cmd::<StbImage>(a, cmd, corpus)
}

/// Step of the truncation sweep over JPEG files (1 = every prefix; the evidence runs use 1).
fn jpeg_trunc_step() -> usize {
    std::env::var("SB_TRUNC_JPEG_STEP")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1)
        .max(1)
}

/// The internal-function differentials call into `stb_image_core::testhooks`, which only the in-process core has.
fn core_only(s: SubjectKind) -> bool {
    s == SubjectKind::Core
}

/// FILE* mode is only meaningful for subjects behind the C ABI.
fn allow_file(j: &Job) -> bool {
    j.opts.subject != SubjectKind::Core
}

pub static COMMANDS: [Command<StbImage>; 14] = [
    Command {
        name: "corpus",
        applies: all_subjects,
        work: corpus,
    },
    Command {
        name: "trunc",
        applies: all_subjects,
        work: trunc,
    },
    Command {
        name: "zlib",
        applies: all_subjects,
        work: zlib,
    },
    Command {
        name: "gen",
        applies: all_subjects,
        work: gen,
    },
    Command {
        name: "helpers",
        applies: core_only,
        work: helpers,
    },
    Command {
        name: "ctx",
        applies: core_only,
        work: ctx,
    },
    Command {
        name: "convert",
        applies: core_only,
        work: convert,
    },
    Command {
        name: "hdr",
        applies: core_only,
        work: hdr,
    },
    Command {
        name: "dims",
        applies: core_only,
        work: dims,
    },
    Command {
        name: "headers",
        applies: core_only,
        work: headers,
    },
    Command {
        name: "zlib2",
        applies: core_only,
        work: zlib2,
    },
    Command {
        name: "header_fixed",
        applies: core_only,
        work: header_fixed,
    },
    Command {
        name: "jpegprefix",
        applies: core_only,
        work: jpeg_prefix,
    },
    Command {
        name: "genjpeg",
        applies: all_subjects,
        work: genjpeg,
    },
];

fn corpus(j: &Job, t: usize, r: &mut Runner) {
    let (seed, nthreads, allow_file) = (j.opts.seed, j.nthreads(), allow_file(j));
    let mut rng = Rng::new(seed.wrapping_add(t as u64));
    for (i, it) in j.corpus.iter().enumerate() {
        if i as u64 % nthreads != t as u64 {
            continue;
        }
        for rq in corpus_requests(&it.data, &mut rng) {
            r.check(&rq);
        }
        if allow_file {
            for rq in file_mode_requests(&it.data) {
                r.check(&rq);
            }
        }
    }
}

fn trunc(j: &Job, t: usize, r: &mut Runner) {
    let (seed, nthreads) = (j.opts.seed, j.nthreads());
    let mut rng = Rng::new(seed.wrapping_add(1000 + t as u64));
    let small: Vec<_> = j.corpus.iter().filter(|it| it.data.len() <= 4000).collect();
    for (i, it) in small.iter().enumerate() {
        if i as u64 % nthreads != t as u64 {
            continue;
        }
        // JPEG prefixes are expensive (three C builds per request): the cargo test sets SB_TRUNC_JPEG_STEP
        let step = if it.data.starts_with(&[0xFF, 0xD8]) {
            jpeg_trunc_step()
        } else {
            1
        };
        for rq in truncation_requests(&it.data, step, &mut rng) {
            r.check(&rq);
        }
    }
    // larger files: coarse sweep
    let big: Vec<_> = j
        .corpus
        .iter()
        .filter(|it| it.data.len() > 4000 && it.data.len() <= 200_000)
        .collect();
    for (i, it) in big.iter().enumerate() {
        if i as u64 % nthreads != t as u64 {
            continue;
        }
        let mut step = (it.data.len() / 400).max(1);
        if it.data.starts_with(&[0xFF, 0xD8]) {
            step = step.max(jpeg_trunc_step());
        }
        for rq in truncation_requests(&it.data, step, &mut rng) {
            r.check(&rq);
        }
    }
}

fn zlib(j: &Job, t: usize, r: &mut Runner) {
    let (seed, cases, nthreads) = (j.opts.seed, j.opts.cases, j.nthreads());
    let mut rng = Rng::new(seed.wrapping_add(2000 + t as u64));
    for _ in 0..(cases / 10 / nthreads).max(1) {
        let rq = zlib_request(&mut rng);
        r.check(&rq);
    }
}

fn gen(j: &Job, t: usize, r: &mut Runner) {
    let (seed, cases, nthreads, allow_file) =
        (j.opts.seed, j.opts.cases, j.nthreads(), allow_file(j));
    let mut rng = Rng::new(seed.wrapping_add(3000 + t as u64));
    let pngs: Vec<&Vec<u8>> = j
        .corpus
        .iter()
        .filter(|it| it.data.starts_with(&pnggen::SIG))
        .map(|it| &it.data)
        .collect();
    let quota = cases / nthreads;
    let mut done = 0u64;
    while done < quota {
        let max_dim = if rng.chance(1, 20) { 200 } else { 40 };
        let which = rng.below(20);
        let input = match which {
            0..=6 => {
                let spec = pnggen::random_spec(&mut rng, max_dim);
                pnggen::build(&mut rng, &spec)
            }
            7..=14 => {
                let spec = pnggen::random_spec(&mut rng, max_dim);
                let v = pnggen::build(&mut rng, &spec);
                let m = pnggen::mutate_png(&mut rng, &v, 1 << 20);
                if rng.chance(1, 4) {
                    pnggen::mutate_png(&mut rng, &m, 1 << 20)
                } else {
                    m
                }
            }
            15..=17 => {
                let base = (*rng.pick(&pngs)).clone();
                pnggen::mutate_png(&mut rng, &base, 1 << 20)
            }
            18 => {
                let base = (*rng.pick(&pngs)).clone();
                pnggen::mutate_bytes(&mut rng, &base)
            }
            _ => {
                let mut v = pnggen::SIG.to_vec();
                v.extend((0..rng.below(100)).map(|_| rng.byte()));
                v
            }
        };
        for _ in 0..3 {
            let rq = random_request(&input, &mut rng, allow_file);
            r.check(&rq);
            done += 1;
        }
    }
}

fn helpers(j: &Job, t: usize, r: &mut Runner) {
    if t != 0 {
        return;
    }
    let mut rng = Rng::new(j.opts.seed.wrapping_add(4000));
    for rq in internal::helper_requests(&mut rng) {
        r.check(&rq);
    }
}

fn ctx(j: &Job, t: usize, r: &mut Runner) {
    let (seed, cases, nthreads) = (j.opts.seed, j.opts.cases, j.nthreads());
    let mut rng = Rng::new(seed.wrapping_add(5000 + t as u64));
    for _ in 0..(cases / 3 / nthreads).max(1) {
        let rq = internal::ctx_request(&mut rng);
        r.check(&rq);
    }
}

fn convert(j: &Job, t: usize, r: &mut Runner) {
    if t != 0 {
        return;
    }
    let mut rng = Rng::new(j.opts.seed.wrapping_add(6000));
    for rq in internal::convfmt_requests(&mut rng) {
        r.check(&rq);
    }
}

fn hdr(j: &Job, t: usize, r: &mut Runner) {
    if t != 0 {
        return;
    }
    let mut rng = Rng::new(j.opts.seed.wrapping_add(7000));
    for rq in internal::hdr_requests(&mut rng) {
        r.check(&rq);
    }
}

fn dims(j: &Job, t: usize, r: &mut Runner) {
    if t != 0 {
        return;
    }
    let mut rng = Rng::new(j.opts.seed.wrapping_add(8000));
    for rq in internal::dims_requests(&mut rng) {
        r.check(&rq);
    }
}

fn headers(j: &Job, t: usize, r: &mut Runner) {
    let (seed, cases, nthreads) = (j.opts.seed, j.opts.cases, j.nthreads());
    let mut rng = Rng::new(seed.wrapping_add(10_000 + t as u64));
    for _ in 0..(cases / 2 / nthreads).max(1) {
        let rq = internal::header_request(&mut rng);
        r.check(&rq);
    }
}

fn zlib2(j: &Job, t: usize, r: &mut Runner) {
    let (seed, cases, nthreads) = (j.opts.seed, j.opts.cases, j.nthreads());
    let mut rng = Rng::new(seed.wrapping_add(9000 + t as u64));
    for _ in 0..(cases / 3 / nthreads).max(1) {
        let rq = internal::zlib_extra_request(&mut rng);
        r.check(&rq);
    }
}

/// A6f step 1: every fixed header vector through the three header ops in all four input configurations, plus the
/// JPEG kill vector in the decode configuration. `build_fast_ac` writes no observable state during the header scan, so
/// the fields it mutates can only be seen by a load (EQUIV_SPOTCHECK section 3 diverges on the first `load8`).
fn header_fixed(_j: &Job, t: usize, r: &mut Runner) {
    if t != 0 {
        return;
    }
    let vectors = internal::header_fixed_vectors();
    for (_name, data) in &vectors {
        for op in [OP_INFO, OP_IS16, OP_ISHDR] {
            for (mode, sched) in header_modes() {
                let mut rq = Request::new(op, data.clone());
                rq.mode = mode;
                rq.sched = sched;
                r.check(&rq);
            }
        }
    }
    let (_, jpeg) = vectors.last().expect("the JPEG kill vector");
    for (mode, sched) in header_modes() {
        let mut rq = Request::new(OP_LOAD8, jpeg.clone());
        rq.mode = mode;
        rq.sched = sched;
        r.check(&rq);
    }
}

/// The four input configurations of A6f step 1: memory, full 128-byte callback refills, and 1- and 7-byte reads.
fn header_modes() -> [(u8, Vec<u16>); 4] {
    [
        (MODE_MEM, vec![]),
        (MODE_CB, vec![]),
        (MODE_CB, vec![1]),
        (MODE_CB, vec![7]),
    ]
}

/// A6d G-A: every prefix (step 1) of the smallest corpus JPEGs - the class where `grow_buffer` runs into the end of the
/// data and `code_bits` is small at the `huff_decode` boundary tests. The whole corpus at step 1 is the evidence-run
/// cost; the A6d proposal allows this capped small-corpus subset for the mutation profile, so the sweep stops once the
/// files it has taken reach this many bytes (every file is taken whole or not at all, so the set is the same on every
/// thread).
const JPEG_PREFIX_BUDGET: usize = 20_000;

fn jpeg_prefix(j: &Job, t: usize, r: &mut Runner) {
    let (seed, nthreads) = (j.opts.seed, j.nthreads());
    let mut rng = Rng::new(seed.wrapping_add(11_000 + t as u64));
    let mut jpegs: Vec<&crate::corpus::Item> = j
        .corpus
        .iter()
        .filter(|it| it.data.starts_with(&jpeggen::SOI))
        .collect();
    jpegs.sort_by_key(|it| it.data.len());
    let mut budget = JPEG_PREFIX_BUDGET;
    for (i, it) in jpegs.iter().enumerate() {
        if it.data.len() > budget {
            continue;
        }
        budget -= it.data.len();
        if i as u64 % nthreads != t as u64 {
            continue;
        }
        for rq in truncation_requests(&it.data, 1, &mut rng) {
            r.check(&rq);
        }
    }
}

fn genjpeg(j: &Job, t: usize, r: &mut Runner) {
    let (seed, cases, nthreads, allow_file) =
        (j.opts.seed, j.opts.cases, j.nthreads(), allow_file(j));
    let mut rng = Rng::new(seed.wrapping_add(4000 + t as u64));
    let jpegs: Vec<&Vec<u8>> = j
        .corpus
        .iter()
        .filter(|it| it.data.starts_with(&jpeggen::SOI) && it.data.len() < 300_000)
        .map(|it| &it.data)
        .collect();
    let quota = cases / nthreads;
    let mut done = 0u64;
    while done < quota {
        let max_dim = if rng.chance(1, 20) { 160 } else { 40 };
        let which = if std::env::var("SB_GEN_VALID_ONLY").is_ok() {
            0
        } else {
            rng.below(20)
        };
        let input = match which {
            0..=6 => {
                let spec = jpeggen::random_spec(&mut rng, max_dim);
                jpeggen::build(&mut rng, &spec)
            }
            7..=14 => {
                let spec = jpeggen::random_spec(&mut rng, max_dim);
                let v = jpeggen::build(&mut rng, &spec);
                let m = jpeggen::mutate_jpeg(&mut rng, &v);
                if rng.chance(1, 4) {
                    jpeggen::mutate_jpeg(&mut rng, &m)
                } else {
                    m
                }
            }
            15..=17 if !jpegs.is_empty() => {
                let base = (*rng.pick(&jpegs)).clone();
                jpeggen::mutate_jpeg(&mut rng, &base)
            }
            18 if !jpegs.is_empty() => {
                let base = (*rng.pick(&jpegs)).clone();
                pnggen::mutate_bytes(&mut rng, &base)
            }
            _ => {
                let mut v = jpeggen::SOI.to_vec();
                v.extend((0..rng.below(100)).map(|_| rng.byte()));
                v
            }
        };
        for _ in 0..3 {
            let rq = random_request(&input, &mut rng, allow_file);
            r.check(&rq);
            done += 1;
        }
    }
}
