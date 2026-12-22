#![forbid(unsafe_code)]
//! Safe-Rust translation of `cJSON.c` v1.7.19 (default configuration; see BENCHMARK.md, section cJSON).
//!
//! Translation is in progress, one function at a time (`translate-fn` skill). An input that reaches an untranslated
//! function answers [`NotTranslated`]; the differential harness counts such a case as unsupported, never as a pass.
//! A family is marked [`Family::translated`] only when all of it is.

pub mod parse;
pub mod tree;

pub use parse::{parse, parse_with_length, parse_with_length_opts, parse_with_opts};

/// The pre-registered format families (BENCHMARK.md, cJSON): the unit for the per-family criteria.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    /// parse + DOM
    Json,
    /// serialize
    Print,
}

impl Family {
    /// Whether this family's code is translated. The harness derives what it compares from this, so it cannot
    /// drift from the core.
    pub fn translated(self) -> bool {
        match self {
            Family::Json | Family::Print => false,
        }
    }
}

/// The answer of every entry point whose C function has not been translated yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotTranslated;

/// The failure text the subjects report for [`NotTranslated`].
pub const NOT_TRANSLATED: &str = "not translated";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_translated_yet() {
        assert!(!Family::Json.translated());
        assert!(!Family::Print.translated());
        assert_eq!(parse_with_length_opts(b"{}", false), Err(NotTranslated));
    }
}
