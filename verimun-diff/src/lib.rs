#![forbid(unsafe_code)]
//! verimun-diff: generic differential-testing machinery for verified C-to-Rust translations.
//!
//! A *target* (plug-in) supplies how to build and talk to its oracle workers, its request/outcome model and opcode
//! space, its case generators, and how to compare a C result with a Rust result. This crate supplies the reusable
//! parts: message framing, the oracle worker supervisor (crash/timeout survival, sanitizer crash signatures), the
//! fail-closed uninitialised-memory rule, panic/hang containment for the in-process subject, statistics, the
//! multi-threaded driver and the JSON-lines report. The plug-in boundary is the [`Target`] trait.
//!
//! No part of this crate knows about any particular C library. First plug-in: `stb_image`
//! (`targets/stb_image/harness`).

pub mod compare;
pub mod corpus;
pub mod driver;
pub mod oracle;
pub mod protocol;
pub mod report;
pub mod rng;
pub mod run;
pub mod stats;
pub mod subject;
pub mod target;

pub use target::{Skip, Target};

/// The crate version, for provenance stamps.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
