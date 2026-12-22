//! stb_image oracle worker builds (sanitized upstream C, the Rust shim, the c2rust baseline), all driven by the same
//! worker program `oracle/worker.c`. The supervisor (crash/timeout survival) is generic: `verimun_diff::oracle::Worker`.

use crate::plugin::StbImage;
use verimun_diff::oracle::asan_env;

/// A persistent oracle worker process.
pub type Worker = verimun_diff::oracle::Worker<StbImage>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// ASan+UBSan, zero-initialised stack and heap (the primary oracle)
    AsanZero,
    /// ASan+UBSan, pattern-initialised stack/heap: differs from AsanZero iff the C reads uninitialised memory
    AsanPattern,
    /// ASan+UBSan, scalar JPEG paths
    NoSimdAsan,
    NoSimdPattern,
    /// plain -O2 default build
    Release,
    ReleaseNoSimd,
    /// the Rust shim behind the C ABI (same protocol, driven by the same worker program)
    Shim,
    /// raw c2rust transpilation behind the C ABI (baseline subject)
    C2rust,
}

impl Kind {
    pub fn exe(self) -> String {
        let dir = option_env!("SB_WORKER_DIR").unwrap_or("build/stb_image/workers");
        let name = match self {
            Kind::AsanZero => "worker_asan_zero",
            Kind::AsanPattern => "worker_asan_pattern",
            Kind::NoSimdAsan => "worker_nosimd_asan",
            Kind::NoSimdPattern => "worker_nosimd_pattern",
            Kind::Release => "worker_release",
            Kind::ReleaseNoSimd => "worker_release_nosimd",
            Kind::Shim => "worker_shim",
            Kind::C2rust => "../workers_c2rust/worker_shim",
        };
        if let Ok(d) = std::env::var("SB_WORKER_DIR") {
            return format!("{d}/{name}");
        }
        format!("{dir}/{name}")
    }
    pub(crate) fn env(self) -> Vec<(&'static str, String)> {
        match self {
            Kind::AsanZero | Kind::NoSimdAsan => asan_env(0),
            Kind::AsanPattern | Kind::NoSimdPattern => asan_env(190),
            _ => vec![],
        }
    }
}
