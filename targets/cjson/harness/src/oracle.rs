//! cJSON oracle worker builds (sanitized upstream C, the -O2 equivalence build, the Rust shim), all driven by the same
//! worker program `oracle/worker.c`. The supervisor (crash/timeout survival) is generic: `verimun_diff::oracle::Worker`.

use crate::plugin::CJson;
use verimun_diff::oracle::asan_env;

/// A persistent oracle worker process.
pub type Worker = verimun_diff::oracle::Worker<CJson>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// ASan+UBSan, zero-initialised stack and heap (the primary oracle)
    AsanZero,
    /// ASan+UBSan, pattern-initialised stack/heap: differs from AsanZero iff the C reads uninitialised memory
    AsanPattern,
    /// clang -O2 -g default build: the pre-registered equivalence build (the reference result)
    Release,
    /// the Rust shim behind the C ABI (same protocol, driven by the same worker program)
    Shim,
}

impl Kind {
    pub fn exe(self) -> String {
        let dir = option_env!("CJ_WORKER_DIR").unwrap_or("build/cjson/workers");
        let name = match self {
            Kind::AsanZero => "worker_asan_zero",
            Kind::AsanPattern => "worker_asan_pattern",
            Kind::Release => "worker_release",
            Kind::Shim => "worker_shim",
        };
        if let Ok(d) = std::env::var("CJ_WORKER_DIR") {
            return format!("{d}/{name}");
        }
        format!("{dir}/{name}")
    }
    pub(crate) fn env(self) -> Vec<(&'static str, String)> {
        match self {
            Kind::AsanZero => asan_env(0),
            Kind::AsanPattern => asan_env(190),
            _ => vec![],
        }
    }
}
