//! Differential runner: runs requests through the C oracle and a subject, classifies, aggregates.

use crate::compare::compare_outside_uninit;
use crate::oracle::Worker;
use crate::protocol::{fnv, Result3};
use crate::stats::Stats;
use crate::target::{Skip, Target};
use std::sync::atomic::{AtomicBool, Ordering};

/// Exit code used when a case hits the per-case time limit and the run is ended (BENCHMARK H1 leaked-thread guard).
pub const EXIT_CASE_TIMEOUT: i32 = 87;

/// The side compared against the C.
pub struct Subj<T: Target> {
    pub kind: T::Subject,
    pub shim: Option<Worker<T>>,
}

impl<T: Target> Subj<T> {
    pub fn new(kind: T::Subject, tag: &str) -> Subj<T> {
        let shim = T::subject_worker(kind).map(|k| {
            Worker::new(k, tag).unwrap_or_else(|e| panic!("spawn {kind:?} subject worker: {e:?}"))
        });
        Subj { kind, shim }
    }
    pub fn run(&mut self, req: &T::Request) -> Result3<T::Outcome> {
        match self.shim.as_mut() {
            None => T::run_in_process(req),
            Some(w) => match w.run(req) {
                Result3::Crash(mut c) => {
                    c.kind = format!("rust-shim-{}", c.kind);
                    Result3::Crash(c)
                }
                o => o,
            },
        }
    }
}

/// When set (by the cargo tests), the first divergence / Rust panic makes every runner skip its remaining cases: the test
/// has already failed, and a mutant that breaks every case would otherwise spend minutes saving repros per case.
pub static FAIL_FAST: AtomicBool = AtomicBool::new(false);
static FAILED: AtomicBool = AtomicBool::new(false);

/// One thread's complete set of workers.
pub struct Runner<T: Target> {
    pub oracle: Worker<T>,
    /// lazily spawned auxiliary C workers (pattern-init twins, reference builds), one per named slot
    aux: Vec<(&'static str, Worker<T>)>,
    pub subj: Subj<T>,
    pub stats: Stats,
    pub repro_dir: Option<std::path::PathBuf>,
    pub label: String,
    pub repro_count: u32,
    /// run the pattern-init C worker on every n-th compared case (0 = only on mismatch)
    pub pattern_every: u64,
    n_compared: u64,
    /// A12 condition: cap divergence samples per family, so one big family cannot use up the budget.
    div_samples: std::collections::HashMap<String, u32>,
}

impl<T: Target> Runner<T> {
    pub fn new(
        kind: T::Subject,
        tag: &str,
        label: &str,
        repro_dir: Option<std::path::PathBuf>,
    ) -> Runner<T> {
        Runner {
            oracle: Worker::new(T::primary_oracle(), tag).expect("spawn C oracle"),
            aux: vec![],
            subj: Subj::new(kind, tag),
            stats: Stats::default(),
            repro_dir,
            label: label.to_string(),
            repro_count: 0,
            pattern_every: 16,
            n_compared: 0,
            div_samples: Default::default(),
        }
    }

    /// The auxiliary worker in `slot`, spawned on first use as `kind` (tag = label + slot). A failed spawn is retried
    /// on the next call.
    pub fn aux_worker(&mut self, slot: &'static str, kind: T::Kind) -> Option<&mut Worker<T>> {
        let i = match self.aux.iter().position(|(s, _)| *s == slot) {
            Some(i) => i,
            None => {
                let w = Worker::new(kind, &format!("{}{}", self.label, slot)).ok()?;
                self.aux.push((slot, w));
                self.aux.len() - 1
            }
        };
        Some(&mut self.aux[i].1)
    }

    fn pattern_worker(&mut self, r: T::Ref) -> Option<&mut Worker<T>> {
        let (slot, kind) = T::pattern_worker(r)?;
        self.aux_worker(slot, kind)
    }

    /// Saves the request's input under the repro directory (at most 100 per runner); returns the file name.
    pub fn save_repro(&mut self, req: &T::Request, what: &str) -> String {
        let Some(dir) = &self.repro_dir else {
            return String::new();
        };
        if self.repro_count >= 100 {
            return String::new();
        }
        self.repro_count += 1;
        let _ = std::fs::create_dir_all(dir);
        let input = T::input(req);
        let name = format!("{}_{:016x}_{}.bin", what, fnv(input), self.repro_count);
        let _ = std::fs::write(dir.join(&name), input);
        name
    }

    /// Run one request through both sides and classify.
    pub fn check(&mut self, req: &T::Request) {
        if FAIL_FAST.load(Ordering::Relaxed) && FAILED.load(Ordering::Relaxed) {
            return;
        }
        if std::env::var_os(T::TRACE_ENV).is_some() {
            eprintln!(
                "TRACE {} hash={:016x}",
                T::describe(req),
                fnv(T::input(req))
            );
        }
        let c_primary = self.oracle.run(req);
        let r = self.subj.run(req);
        let (c, rf) = T::reference(self, req, c_primary);
        let subject = Some(self.subj.kind);
        let mut fam = T::bucket(req, &c);
        match (&c, &r) {
            (Result3::Ok(co), Result3::Ok(ro)) => {
                let st = self.stats.fam.entry(fam.clone()).or_default();
                st.cases += 1;
                match T::pre_compare(req, co, ro) {
                    Skip::No => {}
                    Skip::Unsupported => {
                        st.unsupported += 1;
                        return;
                    }
                    Skip::UnsupportedCounted(counter) => {
                        st.unsupported += 1;
                        self.stats.bump(counter, 1);
                        return;
                    }
                }
                st.compared += 1;
                let key = format!("{}|{}", fam, T::reason_key(req, co));
                *self.stats.reasons.entry(key).or_default() += 1;
                let d = T::compare(co, ro, subject);
                self.n_compared += 1;
                if !d.is_empty() {
                    if let Some(counter) = T::post_compare(req, &d, co, ro) {
                        let st = self.stats.fam.get_mut(&fam).unwrap();
                        st.compared -= 1;
                        st.unsupported += 1;
                        self.stats.bump(counter, 1);
                        return;
                    }
                }
                if self.pattern_every > 0
                    && self.n_compared.is_multiple_of(self.pattern_every)
                    && d.is_empty()
                {
                    let pw = self.pattern_worker(rf);
                    if let Some(pw) = pw {
                        if let Result3::Ok(po) = pw.run(req) {
                            let st = self.stats.fam.get_mut(&fam).unwrap();
                            st.pattern_sampled += 1;
                            if !T::compare(co, &po, None).is_empty() {
                                st.uninit_dep += 1;
                            }
                        }
                    }
                }
                if d.is_empty() {
                    return;
                }
                // Does the C itself read uninitialised memory? Positive evidence: the zero-initialised and the
                // pattern-initialised builds disagree. Even then only the output bytes on which those two C builds
                // disagree are excluded; Rust must equal the zero-initialised C everywhere else (fail closed).
                let mut d = d;
                let pw = self.pattern_worker(rf);
                if let Some(pw) = pw {
                    if let Result3::Ok(po) = pw.run(req) {
                        if !T::compare(co, &po, None).is_empty() {
                            let (rest, masked) = compare_outside_uninit(co, &po, ro, |a, b| {
                                T::compare(a, b, subject)
                            });
                            if rest.is_empty() {
                                self.stats.fam.get_mut(&fam).unwrap().c_uninit += 1;
                                self.stats.bump("c_uninit_excluded_bytes", masked);
                                return;
                            }
                            self.stats.bump("c_uninit_but_rust_differs_elsewhere", 1);
                            d = rest;
                        }
                    }
                }
                let file = self.save_repro(req, &format!("div_{fam}"));
                let st = self.stats.fam.get_mut(&fam).unwrap();
                st.divergences += 1;
                FAILED.store(true, Ordering::Relaxed);
                let n = *self.div_samples.get(&fam).unwrap_or(&0);
                if n < 40 {
                    self.div_samples.insert(fam.clone(), n + 1);
                    self.stats.divergence_samples.push(format!(
                        "{} | {} | file={} | {}",
                        fam,
                        T::describe(req),
                        file,
                        d.join("; ")
                    ));
                }
            }
            (Result3::Crash(ci), Result3::Ok(ro)) => {
                T::on_c_crash(self, req, ro, rf);
                let st = self.stats.fam.entry(fam.clone()).or_default();
                st.cases += 1;
                st.c_crash += 1;
                st.rust_clean_after_c_crash += 1;
                let sig = format!("{}: {}", ci.kind, ci.detail);
                let file = self.save_repro(req, "ccrash");
                let rust = T::describe_clean(req, ro);
                let e = self.stats.crash_sigs.entry(sig).or_insert((
                    0,
                    format!("{} file={} | rust={}", T::describe(req), file, rust),
                ));
                e.0 += 1;
            }
            (Result3::Timeout, Result3::Ok(_)) => {
                fam = "?".into();
                let st = self.stats.fam.entry(fam).or_default();
                st.cases += 1;
                st.c_timeout += 1;
            }
            (_, Result3::Crash(ri)) => {
                let st = self.stats.fam.entry(fam.clone()).or_default();
                st.cases += 1;
                st.rust_panic += 1;
                FAILED.store(true, Ordering::Relaxed);
                let file = self.save_repro(req, "rustpanic");
                if self.stats.panic_samples.len() < 50 {
                    self.stats.panic_samples.push(format!(
                        "{} {} | file={} | {}: {}",
                        fam,
                        T::describe(req),
                        file,
                        ri.kind,
                        ri.detail
                    ));
                }
            }
            (_, Result3::Timeout) => {
                let st = self.stats.fam.entry(fam.clone()).or_default();
                st.cases += 1;
                st.rust_panic += 1;
                FAILED.store(true, Ordering::Relaxed);
                self.stats.panic_samples.push(format!(
                    "{} {} | rust subject timeout",
                    fam,
                    T::describe(req)
                ));
                // H1 (BENCHMARK): a timed-out case leaves its thread running - it cannot be killed safely - and a
                // leaked thread keeps burning CPU, which slows later cases and can turn one slow case into a
                // cascade. So the run ends here, with a distinct marker and exit code. The mutant still registers
                // as a detection, which is the existing treatment for a hang.
                eprintln!(
                    "CASE_TIMEOUT {} {} | first per-case timeout; ending the run (H1 leaked-thread guard)",
                    fam,
                    T::describe(req)
                );
                std::process::exit(EXIT_CASE_TIMEOUT);
            }
        }
    }
}
