//! Per-bucket counters of a differential run and their aggregation across worker threads.

use std::collections::BTreeMap;

/// Counters for one bucket (the target decides the buckets, e.g. the detected input format).
#[derive(Default, Clone, Debug)]
pub struct FamStats {
    pub cases: u64,
    pub compared: u64,
    pub unsupported: u64,
    pub divergences: u64,
    pub c_crash: u64,
    pub c_timeout: u64,
    pub c_uninit: u64,
    /// compared cases (sampled) whose C result depends on uninitialised memory (zero-init vs pattern-init differ)
    pub uninit_dep: u64,
    pub pattern_sampled: u64,
    pub rust_panic: u64,
    pub rust_clean_after_c_crash: u64,
}

#[derive(Default, Clone, Debug)]
pub struct Stats {
    pub fam: BTreeMap<String, FamStats>,
    /// crash signature -> (count, example description)
    pub crash_sigs: BTreeMap<String, (u64, String)>,
    /// (bucket, failure reason or "<success>") -> compared cases
    pub reasons: BTreeMap<String, u64>,
    pub divergence_samples: Vec<String>,
    pub panic_samples: Vec<String>,
    /// named event counters (e.g. SSE2-vs-scalar C differences)
    pub counters: BTreeMap<String, u64>,
}

impl Stats {
    pub fn merge(&mut self, o: &Stats) {
        for (k, v) in &o.fam {
            let e = self.fam.entry(k.clone()).or_default();
            e.cases += v.cases;
            e.compared += v.compared;
            e.unsupported += v.unsupported;
            e.divergences += v.divergences;
            e.c_crash += v.c_crash;
            e.c_timeout += v.c_timeout;
            e.c_uninit += v.c_uninit;
            e.uninit_dep += v.uninit_dep;
            e.pattern_sampled += v.pattern_sampled;
            e.rust_panic += v.rust_panic;
            e.rust_clean_after_c_crash += v.rust_clean_after_c_crash;
        }
        for (k, v) in &o.counters {
            *self.counters.entry(k.clone()).or_default() += v;
        }
        for (k, v) in &o.reasons {
            *self.reasons.entry(k.clone()).or_default() += v;
        }
        for (k, v) in &o.crash_sigs {
            let e = self.crash_sigs.entry(k.clone()).or_insert((0, v.1.clone()));
            e.0 += v.0;
        }
        for s in &o.divergence_samples {
            if self.divergence_samples.len() < 200 {
                self.divergence_samples.push(s.clone());
            }
        }
        for s in &o.panic_samples {
            if self.panic_samples.len() < 50 {
                self.panic_samples.push(s.clone());
            }
        }
    }
    pub fn total(&self) -> FamStats {
        let mut t = FamStats::default();
        for v in self.fam.values() {
            t.cases += v.cases;
            t.compared += v.compared;
            t.unsupported += v.unsupported;
            t.divergences += v.divergences;
            t.c_crash += v.c_crash;
            t.c_timeout += v.c_timeout;
            t.c_uninit += v.c_uninit;
            t.uninit_dep += v.uninit_dep;
            t.pattern_sampled += v.pattern_sampled;
            t.rust_panic += v.rust_panic;
            t.rust_clean_after_c_crash += v.rust_clean_after_c_crash;
        }
        t
    }
    /// Adds `n` to the named event counter.
    pub fn bump(&mut self, counter: &str, n: u64) {
        *self.counters.entry(counter.into()).or_default() += n;
    }
}
