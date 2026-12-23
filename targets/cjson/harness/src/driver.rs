//! cJSON case generators (the `cjdiff` commands), registered with the generic driver (`verimun_diff::driver`); shared by
//! the `cjdiff` binary and the cargo tests.
use crate::corpus::Item;
use crate::gen;
use crate::plugin::CJson;
use crate::protocol::*;
use crate::rng::Rng;
use crate::run::*;
use std::sync::Arc;
use verimun_diff::driver::{all_subjects, Command};

pub type Opts = verimun_diff::driver::Opts<SubjectKind>;
type Job = verimun_diff::driver::Job<CJson>;

/// Run one of the commands in [`COMMANDS`]; an unknown command exits with status 2.
pub fn run_cmd(a: &Opts, cmd: &str, corpus: Arc<Vec<Item>>) -> Stats {
    verimun_diff::driver::run_cmd::<CJson>(a, cmd, corpus)
}

pub static COMMANDS: [Command<CJson>; 3] = [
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
        name: "gen",
        applies: all_subjects,
        work: gen_cmd,
    },
];

/// Every API/setting combination on one input: each op, require_null_terminated on/off, the input with and without
/// a NUL terminator, and for `cJSON_PrintBuffered` prebuffer sizes 0, 1, 256 with fmt on/off.
pub fn requests_for(data: &[u8]) -> Vec<Request> {
    let mut nul = data.to_vec();
    nul.push(0);
    let mut v = vec![];
    for d in [data.to_vec(), nul] {
        for rn in [0, FLAG_REQUIRE_NULL] {
            for op in [OP_PARSE, OP_PRINT, OP_PRINT_FMT] {
                v.push(Request {
                    flags: rn,
                    ..Request::new(op, d.clone())
                });
            }
            for aux in [0, 1, 256] {
                for fmt in [0, FLAG_FMT] {
                    v.push(Request {
                        flags: rn | fmt,
                        aux,
                        ..Request::new(OP_PRINT_BUFFERED, d.clone())
                    });
                }
            }
        }
    }
    v
}

fn corpus(j: &Job, t: usize, r: &mut Runner) {
    for (i, it) in j.corpus.iter().enumerate() {
        if i as u64 % j.nthreads() == t as u64 {
            for rq in requests_for(&it.data) {
                r.check(&rq);
            }
        }
    }
}

/// Every prefix of every corpus file, parsed and printed.
fn trunc(j: &Job, t: usize, r: &mut Runner) {
    let mut k = 0u64;
    for it in j.corpus.iter() {
        for n in 0..=it.data.len() {
            k += 1;
            if k % j.nthreads() != t as u64 {
                continue;
            }
            for op in [OP_PARSE, OP_PRINT] {
                r.check(&Request::new(op, it.data[..n].to_vec()));
            }
        }
    }
}

/// `cases` random requests: generated documents, mutated generated documents and mutated corpus files, with a random
/// op and settings.
fn gen_cmd(j: &Job, t: usize, r: &mut Runner) {
    let mut rng = Rng::new(j.opts.seed ^ (t as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    let n = j.opts.cases / j.nthreads() + u64::from((t as u64) < j.opts.cases % j.nthreads());
    for _ in 0..n {
        let data = match rng.below(3) {
            0 => gen::document(&mut rng),
            1 => {
                let d = gen::document(&mut rng);
                gen::mutate(&mut rng, &d)
            }
            _ if !j.corpus.is_empty() => {
                let it = rng.pick(&j.corpus[..]);
                gen::mutate(&mut rng, &it.data)
            }
            _ => gen::document(&mut rng),
        };
        let op = rng.below(4) as u8;
        let mut rq = Request::new(op, data);
        rq.flags = rng.below(4) as u8;
        rq.aux = *rng.pick(&[0, 1, 2, 16, 256, 4096, -1]);
        r.check(&rq);
    }
}
