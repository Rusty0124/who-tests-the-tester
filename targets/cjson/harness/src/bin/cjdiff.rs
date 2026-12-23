//! cjdiff: differential driver CLI.
use cjh::corpus::load_corpus;
use cjh::driver::Opts;
use cjh::run::*;
use std::sync::Arc;
use std::time::Instant;
use verimun_diff::report::RunInfo;

struct Args {
    cmd: String,
    subject: SubjectKind,
    cases: u64,
    seed: u64,
    threads: usize,
    json: Option<String>,
    quiet: bool,
    label: String,
    pattern_every: u64,
}

impl Args {
    fn opts(&self) -> Opts {
        Opts {
            subject: self.subject,
            cases: self.cases,
            seed: self.seed,
            threads: self.threads,
            label: self.label.clone(),
            pattern_every: self.pattern_every,
        }
    }
}

fn parse() -> Args {
    let mut a = Args {
        cmd: "all".into(),
        subject: SubjectKind::Core,
        cases: 100_000,
        seed: 1,
        threads: 0,
        json: None,
        quiet: false,
        label: "run".into(),
        pattern_every: 16,
    };
    let v: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    if let Some(c) = v.first() {
        if !c.starts_with("--") {
            a.cmd = c.clone();
            i = 1;
        }
    }
    while i < v.len() {
        let val = |i: usize| v.get(i + 1).cloned().unwrap_or_default();
        match v[i].as_str() {
            "--subject" => {
                a.subject = match val(i).as_str() {
                    "shim" => SubjectKind::Shim,
                    _ => SubjectKind::Core,
                };
                i += 1;
            }
            "--cases" => {
                a.cases = val(i).parse().unwrap_or(a.cases);
                i += 1;
            }
            "--seed" => {
                a.seed = val(i).parse().unwrap_or(1);
                i += 1;
            }
            "--threads" => {
                a.threads = val(i).parse().unwrap_or(0);
                i += 1;
            }
            "--json" => {
                a.json = Some(val(i));
                i += 1;
            }
            "--label" => {
                a.label = val(i);
                i += 1;
            }
            "--pattern-every" => {
                a.pattern_every = val(i).parse().unwrap_or(16);
                i += 1;
            }
            "--quiet" => a.quiet = true,
            _ => {}
        }
        i += 1;
    }
    if a.threads == 0 {
        a.threads = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4)
            .min(12);
    }
    a
}

fn emit(a: &Args, cmd: &str, stats: &Stats, secs: f64) -> bool {
    let info = RunInfo {
        label: &a.label,
        subject: &a.subject,
        seed: a.seed,
        json: a.json.as_deref(),
        quiet: a.quiet,
    };
    verimun_diff::report::emit(&info, cmd, stats, secs)
}

fn main() {
    let a = parse();
    let t0 = Instant::now();
    let corpus: Arc<Vec<_>> = Arc::new(load_corpus());
    if a.cmd == "replay" {
        // replay <file> : every request combination on one input, printing both sides' summaries
        let path = std::env::args().nth(2).expect("replay <file>");
        let data = std::fs::read(&path).expect("read");
        let mut w = cjh::oracle::Worker::new(cjh::oracle::Kind::Release, "replay").expect("worker");
        for rq in cjh::driver::requests_for(&data) {
            let c = w.run(&rq);
            let r = cjh::subject::run_core(&rq);
            let f = |x: &cjh::protocol::Result3| match x {
                cjh::protocol::Result3::Ok(o) => o.summary(),
                other => format!("{other:?}"),
            };
            println!("{}\n  C   : {}\n  Rust: {}", rq.describe(), f(&c), f(&r));
        }
        return;
    }
    let mut all_ok = true;
    let cmds: Vec<String> = if a.cmd == "all" {
        vec!["corpus".into(), "trunc".into(), "gen".into()]
    } else {
        vec![a.cmd.clone()]
    };
    for cmd in cmds {
        let t1 = Instant::now();
        let stats = cjh::driver::run_cmd(&a.opts(), &cmd, corpus.clone());
        all_ok &= emit(&a, &cmd, &stats, t1.elapsed().as_secs_f64());
    }
    if !a.quiet {
        println!(
            "total {:.1}s  {}",
            t0.elapsed().as_secs_f64(),
            if all_ok {
                "OK: zero divergences, zero Rust panics"
            } else {
                "FAILURES"
            }
        );
    }
    std::process::exit(if all_ok { 0 } else { 1 });
}
