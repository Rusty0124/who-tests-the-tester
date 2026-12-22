//! Result output of a differential run: JSON lines (the raw evidence format read by the summary scripts) and the
//! console table. The JSON field names and order are a contract with `tools/`; do not change them.

use crate::stats::Stats;
use std::fmt::Debug;

/// Identifies one run in every JSON line.
pub struct RunInfo<'a> {
    pub label: &'a str,
    /// printed with `{:?}` (e.g. `Core`, `Shim`)
    pub subject: &'a dyn Debug,
    pub seed: u64,
    /// append JSON lines to this file
    pub json: Option<&'a str>,
    pub quiet: bool,
}

pub fn json_escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => o.push_str("\\\\"),
            '"' => o.push_str("\\\""),
            c if (c as u32) < 0x20 || c == '\u{7f}' => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o
}

/// Writes the JSON lines for `stats` (if `a.json` is set) and the console summary (unless `a.quiet`). Returns false
/// if any bucket other than `?` has a divergence or a Rust panic, or the totals do.
pub fn emit(a: &RunInfo, cmd: &str, stats: &Stats, secs: f64) -> bool {
    let mut ok = true;
    let mut lines = vec![];
    for (fam, s) in &stats.fam {
        lines.push(format!(
            "{{\"run\":\"{}\",\"cmd\":\"{}\",\"subject\":\"{:?}\",\"family\":\"{}\",\"seed\":{},\"cases\":{},\"compared\":{},\"unsupported\":{},\"divergences\":{},\"c_crash\":{},\"c_timeout\":{},\"c_uninit\":{},\"uninit_dep\":{},\"pattern_sampled\":{},\"rust_panic\":{},\"rust_clean_after_c_crash\":{},\"secs\":{:.1}}}",
            a.label, cmd, a.subject, fam, a.seed, s.cases, s.compared, s.unsupported, s.divergences, s.c_crash, s.c_timeout, s.c_uninit, s.uninit_dep, s.pattern_sampled, s.rust_panic, s.rust_clean_after_c_crash, secs
        ));
        if fam != "?" && (s.divergences > 0 || s.rust_panic > 0) {
            ok = false;
        }
    }
    let t = stats.total();
    if t.rust_panic > 0 || t.divergences > 0 {
        ok = false;
    }
    for (k, n) in &stats.counters {
        lines.push(format!(
            "{{\"run\":\"{}\",\"cmd\":\"{}\",\"counter\":\"{}\",\"count\":{}}}",
            a.label, cmd, k, n
        ));
    }
    for (sig, (n, ex)) in &stats.crash_sigs {
        lines.push(format!("{{\"run\":\"{}\",\"cmd\":\"{}\",\"crash_signature\":\"{}\",\"count\":{},\"example\":\"{}\"}}", a.label, cmd, json_escape(sig), n, json_escape(ex)));
    }
    for (k, n) in &stats.reasons {
        lines.push(format!(
            "{{\"run\":\"{}\",\"cmd\":\"{}\",\"reason_key\":\"{}\",\"count\":{}}}",
            a.label,
            cmd,
            json_escape(k),
            n
        ));
    }
    for d in &stats.divergence_samples {
        lines.push(format!(
            "{{\"run\":\"{}\",\"cmd\":\"{}\",\"divergence\":\"{}\"}}",
            a.label,
            cmd,
            json_escape(d)
        ));
    }
    for d in &stats.panic_samples {
        lines.push(format!(
            "{{\"run\":\"{}\",\"cmd\":\"{}\",\"rust_panic\":\"{}\"}}",
            a.label,
            cmd,
            json_escape(d)
        ));
    }
    if let Some(p) = a.json {
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(p)
            .expect("open json");
        for l in &lines {
            writeln!(f, "{l}").ok();
        }
    }
    if !a.quiet {
        println!("== {} ({:?}) {:.1}s", cmd, a.subject, secs);
        println!(
            "{:<8} {:>10} {:>10} {:>11} {:>6} {:>8} {:>10} {:>6}",
            "family",
            "cases",
            "compared",
            "unsupported",
            "DIVERG",
            "c_crash",
            "uninit_dep",
            "PANIC"
        );
        for (fam, s) in &stats.fam {
            println!(
                "{:<8} {:>10} {:>10} {:>11} {:>6} {:>8} {:>10} {:>6}",
                fam,
                s.cases,
                s.compared,
                s.unsupported,
                s.divergences,
                s.c_crash,
                format!("{}/{}", s.uninit_dep, s.pattern_sampled),
                s.rust_panic
            );
        }
        for (k, n) in &stats.counters {
            println!("  counter {k} = {n}");
        }
        for d in stats.divergence_samples.iter().take(10) {
            println!("  DIVERGENCE: {d}");
        }
        for d in stats.panic_samples.iter().take(10) {
            println!("  RUST PANIC: {d}");
        }
        for (sig, (n, ex)) in stats.crash_sigs.iter().take(10) {
            println!("  C crash x{n}: {sig}   e.g. {ex}");
        }
    }
    ok
}
