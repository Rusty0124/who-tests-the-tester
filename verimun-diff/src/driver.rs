//! Running differential work on several threads, and the registry of a target's case generators (commands).

use crate::corpus::Item;
use crate::run::Runner;
use crate::stats::Stats;
use crate::target::Target;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct Opts<S> {
    pub subject: S,
    pub cases: u64,
    pub seed: u64,
    pub threads: usize,
    pub label: String,
    pub pattern_every: u64,
}

/// Run `work` (each thread produces its share of requests lazily) on `threads` runners; returns the merged statistics.
pub fn parallel<T: Target, F>(a: &Opts<T::Subject>, cmd: &str, work: F) -> Stats
where
    F: Fn(usize, &mut Runner<T>) + Send + Sync + 'static,
{
    let work = Arc::new(work);
    let total = Arc::new(Mutex::new(Stats::default()));
    let repro = T::repro_root().join(&a.label);
    let mut hs = vec![];
    for t in 0..a.threads {
        let (work, total) = (work.clone(), total.clone());
        let (kind, label, repro, pe) = (
            a.subject,
            format!("{}_{}_{}", a.label, cmd, t),
            repro.clone(),
            a.pattern_every,
        );
        hs.push(std::thread::spawn(move || {
            let mut r = Runner::<T>::new(kind, &label, &label, Some(repro));
            r.pattern_every = pe;
            work(t, &mut r);
            total.lock().unwrap().merge(&r.stats);
        }));
    }
    join_all(hs);
    let s = total.lock().unwrap().clone();
    s
}

/// Join every worker thread; a thread that panicked fails the run with its panic message (a swallowed panic would
/// silently drop that thread's cases and its statistics).
pub fn join_all(hs: Vec<std::thread::JoinHandle<()>>) {
    let mut failures = vec![];
    for h in hs {
        if let Err(e) = h.join() {
            let msg = e
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_else(|| "<non-string panic payload>".into());
            failures.push(msg);
        }
    }
    if !failures.is_empty() {
        panic!(
            "{} worker thread(s) panicked: {}",
            failures.len(),
            failures.join(" | ")
        );
    }
}

/// Everything a case generator sees: the run options and the corpus.
pub struct Job<T: Target> {
    pub opts: Opts<T::Subject>,
    pub corpus: Arc<Vec<Item>>,
}

impl<T: Target> Job<T> {
    pub fn nthreads(&self) -> u64 {
        self.opts.threads as u64
    }
}

/// A named case generator. `work(job, t, runner)` produces thread `t`'s share of the cases and checks each one.
pub struct Command<T: Target> {
    pub name: &'static str,
    /// subjects this command runs against; for any other subject the command is a no-op
    pub applies: fn(T::Subject) -> bool,
    pub work: fn(&Job<T>, usize, &mut Runner<T>),
}

/// Any subject.
pub fn all_subjects<S>(_: S) -> bool {
    true
}

/// Runs the target's command `cmd` on `a.threads` threads. An unknown command exits the process with status 2.
pub fn run_cmd<T: Target>(a: &Opts<T::Subject>, cmd: &str, corpus: Arc<Vec<Item>>) -> Stats {
    let Some(c) = T::commands().iter().find(|c| c.name == cmd) else {
        eprintln!("unknown command {cmd}");
        std::process::exit(2);
    };
    if !(c.applies)(a.subject) {
        return Stats::default();
    }
    let job = Arc::new(Job::<T> {
        opts: a.clone(),
        corpus,
    });
    let work = c.work;
    parallel::<T, _>(a, c.name, move |t, r| work(&job, t, r))
}
