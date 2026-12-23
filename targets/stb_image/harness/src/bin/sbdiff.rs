//! sbdiff: differential driver CLI.
use sbh::corpus::load_corpus;
use sbh::driver::Opts;
use sbh::run::*;
use std::sync::Arc;
use std::time::Instant;
use verimun_diff::report::{json_escape, RunInfo};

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
    /// One input file to use instead of the corpus (A8 run 1: replay a single artifact through the normal
    /// comparison path, with stats and a JSON line, not just the `replay` printout).
    file: Option<String>,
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

fn run_cmd(a: &Args, cmd: &str, corpus: Arc<Vec<sbh::corpus::Item>>) -> Stats {
    sbh::driver::run_cmd(&a.opts(), cmd, corpus)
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
        file: None,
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
                    "c2rust" => SubjectKind::C2rust,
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
            "--file" => {
                a.file = Some(val(i));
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
    let corpus: Arc<Vec<_>> = match &a.file {
        Some(p) => {
            let data = std::fs::read(p).unwrap_or_else(|e| panic!("--file {p}: {e}"));
            eprintln!(
                "[sbdiff] corpus replaced by --file: {p} ({} bytes)",
                data.len()
            );
            Arc::new(vec![sbh::corpus::Item {
                name: p.clone(),
                data,
            }])
        }
        None => Arc::new(load_corpus()),
    };
    if a.cmd == "replay" {
        // replay <file> : every request combination on one input, printing both sides' summaries
        let path = std::env::args().nth(2).expect("replay <file>");
        let data = std::fs::read(&path).expect("read");
        let mut rng = sbh::rng::Rng::new(1);
        let kind = match std::env::var("SB_ORACLE").as_deref() {
            Ok("nosimd") => sbh::oracle::Kind::NoSimdAsan,
            Ok("releasenosimd") => sbh::oracle::Kind::ReleaseNoSimd,
            Ok("release") => sbh::oracle::Kind::Release,
            _ => sbh::oracle::Kind::AsanZero,
        };
        let mut w = sbh::oracle::Worker::new(kind, "replay").expect("worker");
        for rq in sbh::cases::corpus_requests(&data, &mut rng) {
            let c = w.run(&rq);
            let r = sbh::subject::run_core(&rq);
            let f = |x: &sbh::protocol::Result3| match x {
                sbh::protocol::Result3::Ok(o) => o.summary(),
                other => format!("{other:?}"),
            };
            println!("{}\n  C   : {}\n  Rust: {}", rq.describe(), f(&c), f(&r));
        }
        return;
    }
    if a.cmd == "simd" || a.cmd == "simdgen" {
        // SSE2 C vs scalar C on JPEG inputs (corpus requests, or generated/mutated JPEGs)
        let st = sbh::simd::run_simd(&a.opts(), corpus, a.cmd == "simdgen");
        println!(
            "simd[{}]: compared={} identical={} different={} crash_mismatch={}",
            a.cmd, st.compared, st.identical, st.different, st.crash_mismatch
        );
        for sm in &st.samples {
            println!("  DIFF: {sm}");
        }
        if let Some(p) = &a.json {
            use std::io::Write;
            let mut f = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(p)
                .expect("open json");
            writeln!(f, "{{\"run\":\"{}\",\"cmd\":\"{}\",\"simd\":true,\"seed\":{},\"compared\":{},\"identical\":{},\"different\":{},\"crash_mismatch\":{}}}", a.label, a.cmd, a.seed, st.compared, st.identical, st.different, st.crash_mismatch).ok();
            for sm in &st.samples {
                writeln!(
                    f,
                    "{{\"run\":\"{}\",\"cmd\":\"{}\",\"simd_diff\":\"{}\"}}",
                    a.label,
                    a.cmd,
                    json_escape(sm)
                )
                .ok();
            }
        }
        return;
    }
    if a.cmd == "writejpegs" {
        // writejpegs --seed S --cases N --label DIR : dump N generated (unmutated) JPEGs
        let mut rng = sbh::rng::Rng::new(a.seed);
        std::fs::create_dir_all(&a.label).ok();
        for i in 0..a.cases {
            let spec = sbh::jpeggen::random_spec(&mut rng, 40);
            let d = sbh::jpeggen::build(&mut rng, &spec);
            std::fs::write(format!("{}/gen_{i:04}.jpg", a.label), d).ok();
            std::fs::write(format!("{}/gen_{i:04}.txt", a.label), format!("{spec:?}")).ok();
        }
        return;
    }
    if a.cmd == "demo" {
        std::process::exit(demo(&a, corpus));
    }
    let mut all_ok = true;
    let cmds: Vec<String> = if a.cmd == "all" {
        vec!["corpus".into(), "trunc".into(), "zlib".into(), "gen".into()]
    } else {
        vec![a.cmd.clone()]
    };
    for cmd in cmds {
        let t1 = Instant::now();
        let stats = run_cmd(&a, &cmd, corpus.clone());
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

/// The 60-second demo: corpus table + 100,000 mutated hostile inputs, coloured.
fn demo(a: &Args, corpus: Arc<Vec<sbh::corpus::Item>>) -> i32 {
    let (g, r, b, d, c, n) = (
        "\x1b[32m", "\x1b[31m", "\x1b[1m", "\x1b[2m", "\x1b[36m", "\x1b[0m",
    );
    let subj = if a.subject == SubjectKind::Shim {
        "Rust shim behind the stb_image C ABI"
    } else {
        "safe Rust core"
    };
    println!("{b}stb_image.h v2.30: original C (ASan+UBSan, forked workers) vs {subj}{n}");
    println!("{d}corpus: {} image files; every channel count 0-4, 8/16-bit + float + info APIs, flip on/off, memory + callback input{n}", corpus.len());
    let t0 = Instant::now();
    let mut a2 = Args {
        cmd: "corpus".into(),
        subject: a.subject,
        cases: a.cases,
        seed: a.seed,
        threads: a.threads,
        json: a.json.clone(),
        quiet: true,
        label: a.label.clone(),
        pattern_every: 0,
        file: None,
    };
    let s1 = run_cmd(&a2, "corpus", corpus.clone());
    println!("\n{c}[1/2]{n} corpus differential");
    println!(
        "      {b}{:<9}{n} {:>9} {:>11} {:>12}",
        "format", "requests", "identical", "status"
    );
    let mut ok = true;
    for (fam, s) in &s1.fam {
        if fam == "?" || fam == "zlib" {
            continue;
        }
        if s.compared > 0 {
            let same = s.compared - s.divergences;
            let col = if s.divergences == 0 { g } else { r };
            if s.divergences > 0 {
                ok = false;
            }
            println!(
                "      {:<9} {:>9} {col}{:>11}{n} {col}{:>12}{n}",
                fam,
                s.cases,
                same,
                if s.divergences == 0 {
                    "VERIFIED"
                } else {
                    "DIVERGES"
                }
            );
        } else {
            println!(
                "      {:<9} {:>9} {d}{:>11}{n} {d}{:>12}{n}",
                fam, s.cases, "-", "not translated"
            );
        }
    }
    let n_hostile = 100_000u64;
    a2.cases = n_hostile;
    a2.seed = a.seed.wrapping_add(77);
    println!("\n{c}[2/2]{n} {n_hostile} mutated / hostile PNG inputs (structure-aware chunk mutation, boundary header fields, truncation, bit flips)");
    let s2 = run_cmd(&a2, "gen", corpus.clone());
    let t = s2.total();
    let col = if t.divergences == 0 && t.rust_panic == 0 {
        g
    } else {
        r
    };
    if t.divergences > 0 || t.rust_panic > 0 {
        ok = false;
    }
    println!(
        "      {b}{}{n} requests compared: {col}{} divergences, {} Rust panics{n}",
        t.compared, t.divergences, t.rust_panic
    );
    let mut ok_reasons: Vec<(&String, &u64)> = s2
        .reasons
        .iter()
        .filter(|(k, _)| k.starts_with("png|"))
        .collect();
    ok_reasons.sort_by(|x, y| y.1.cmp(x.1));
    println!("      {d}distinct C outcomes exercised (success + every failure reason), all matched byte-for-byte: {}{n}", ok_reasons.len());
    if !s2.crash_sigs.is_empty() {
        println!("      {b}inputs where the sanitized C crashed (Rust returned a clean error/result instead):{n}");
        for (sig, (cnt, ex)) in s2.crash_sigs.iter().take(6) {
            println!(
                "        {r}C: {}{n}  x{cnt}",
                sig.chars().take(150).collect::<String>()
            );
            println!(
                "        {g}Rust: {}{n}",
                ex.split(" | rust=").nth(1).unwrap_or("clean result")
            );
        }
    } else {
        println!("      {d}no sanitizer reports in this run (the C survived every input){n}");
    }
    for dv in s2
        .divergence_samples
        .iter()
        .chain(s1.divergence_samples.iter())
        .take(5)
    {
        println!("      {r}DIVERGENCE: {dv}{n}");
    }
    let total = s1.total().compared + t.compared;
    println!(
        "\n{b}{}{n} {total} comparisons in {:.0}s; report: report/index.html",
        if ok {
            format!("{g}ALL IDENTICAL{n}")
        } else {
            format!("{r}FAILURES{n}")
        },
        t0.elapsed().as_secs_f64()
    );
    if ok {
        0
    } else {
        1
    }
}
