//! The plug-in boundary: what a C library must provide to be differentially tested by this crate.

use crate::compare::Observed;
use crate::driver::Command;
use crate::oracle::Wire;
use crate::protocol::Result3;
use crate::run::Runner;
use std::fmt::Debug;
use std::path::PathBuf;

/// What to do with a case where both sides returned, before the outcomes are compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skip {
    /// compare it
    No,
    /// count it as unsupported (e.g. the C ran a decoder that is not translated)
    Unsupported,
    /// count it as unsupported and bump the named counter
    UnsupportedCounted(&'static str),
}

/// One C library being translated, exposed to the generic differential machinery.
///
/// A plug-in owns its request/outcome model and opcode space ([`Wire`]), its oracle worker builds ([`Wire::Kind`]),
/// its subjects, its case generators ([`Target::commands`]) and its comparison rule ([`Target::compare`]). The generic
/// [`Runner`] owns the classification flow: unsupported/compared/diverged bookkeeping, periodic pattern-init sampling,
/// the fail-closed uninitialised-memory exclusion, crash signatures, repro files and fail-fast. A plug-in must not
/// weaken the comparison rules: those are the evidence, and a plug-in that weakens them is a bug.
pub trait Target: Wire<Outcome: Observed> {
    /// What the C is compared against: the in-process Rust, or Rust behind the C ABI in a worker process.
    type Subject: Copy + Eq + Debug + Send + Sync + 'static;
    /// Which reference build [`Target::reference`] chose for a case (e.g. SIMD vs scalar C).
    type Ref: Copy + Default;

    /// Human-readable target name, e.g. `"stb_image"`.
    const NAME: &'static str;
    /// Environment variable that, when set, traces every request to stderr.
    const TRACE_ENV: &'static str;

    // ---- oracle workers and subjects ----

    /// The primary C oracle (normally the sanitized, zero-initialised build).
    fn primary_oracle() -> Self::Kind;
    /// The worker that runs `subject`, or `None` for the in-process Rust ([`Target::run_in_process`]).
    fn subject_worker(subject: Self::Subject) -> Option<Self::Kind>;
    /// Runs one request on the in-process Rust; panics and hangs must come back as `Crash` / `Timeout`
    /// (see [`crate::subject`]).
    fn run_in_process(req: &Self::Request) -> Result3<Self::Outcome>;

    // ---- requests ----

    /// One-line description of a request for samples and traces.
    fn describe(req: &Self::Request) -> String;
    /// The input bytes of a request (saved as the repro file).
    fn input(req: &Self::Request) -> &[u8];

    // ---- comparison hooks ----

    /// Field-by-field comparison; returns the differing fields (empty = identical). `subject` is the subject kind for
    /// C-vs-Rust comparisons and `None` for C-vs-C comparisons (pattern-init twin, reference builds).
    fn compare(c: &Self::Outcome, r: &Self::Outcome, subject: Option<Self::Subject>)
        -> Vec<String>;
    /// The statistics bucket of a case (e.g. the detected format), given the reference C result.
    fn bucket(req: &Self::Request, c: &Result3<Self::Outcome>) -> String;
    /// Cases that are counted but not compared.
    fn pre_compare(_req: &Self::Request, _c: &Self::Outcome, _r: &Self::Outcome) -> Skip {
        Skip::No
    }
    /// A difference `d` that turns out not to be a divergence of the translated code: `Some(counter)` re-counts the
    /// case as unsupported and bumps `counter`.
    fn post_compare(
        _req: &Self::Request,
        _d: &[String],
        _c: &Self::Outcome,
        _r: &Self::Outcome,
    ) -> Option<&'static str> {
        None
    }
    /// The outcome key (failure reason or success) of a compared C result, for the coverage table.
    fn reason_key(req: &Self::Request, c: &Self::Outcome) -> String;
    /// Short description of a clean Rust outcome where the C crashed.
    fn describe_clean(req: &Self::Request, r: &Self::Outcome) -> String;
    /// Chooses the reference C result from the primary oracle's (e.g. re-runs a scalar build). May use auxiliary
    /// workers and counters through `runner`.
    fn reference(
        _runner: &mut Runner<Self>,
        _req: &Self::Request,
        primary: Result3<Self::Outcome>,
    ) -> (Result3<Self::Outcome>, Self::Ref) {
        (primary, Self::Ref::default())
    }
    /// The pattern-initialised twin of the reference build `r`: (worker slot, kind). `None` disables the
    /// uninitialised-memory checks.
    fn pattern_worker(r: Self::Ref) -> Option<(&'static str, Self::Kind)>;
    /// Extra checks when the reference C crashed and the Rust returned `rust` (e.g. compare with a non-sanitized
    /// build). Runs before the crash is recorded.
    fn on_c_crash(
        _runner: &mut Runner<Self>,
        _req: &Self::Request,
        _rust: &Self::Outcome,
        _r: Self::Ref,
    ) {
    }

    // ---- driver ----

    /// Directory under which each run's repro files go (`<repro_root>/<label>`).
    fn repro_root() -> PathBuf;
    /// The case generators, by command name.
    fn commands() -> &'static [Command<Self>];
}
