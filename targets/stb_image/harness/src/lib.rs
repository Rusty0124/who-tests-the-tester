// Style-only lint: `chunks_exact(N)` on wire bytes mirrors the C loops.
#![allow(clippy::chunks_exact_to_as_chunks)]
// Style-only lints in the JPEG generator (bit-level encoder written to mirror the format description).
#![allow(
    clippy::needless_range_loop,
    clippy::explicit_counter_loop,
    clippy::manual_is_multiple_of
)]
//! Differential test harness: sanitized upstream C (forked workers) vs the Rust core / shim.
pub mod cases;
pub mod compare;
pub mod corpus;
pub mod driver;
pub mod internal;
pub mod jpeggen;
pub mod oracle;
pub mod plugin;
pub mod pnggen;
pub mod protocol;
pub mod rng;
pub mod run;
pub mod simd;
pub mod subject;
