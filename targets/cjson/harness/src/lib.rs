//! Differential test harness: sanitized upstream cJSON (forked workers) vs the Rust core / shim.
pub mod compare;
pub mod corpus;
pub mod driver;
pub mod gen;
pub mod oracle;
pub mod plugin;
pub mod protocol;
pub mod rng;
pub mod run;
pub mod subject;
