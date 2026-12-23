//! `stb_image` as a `verimun-diff` plug-in: the [`Wire`] (worker protocol and builds) and [`Target`] (subjects, cases,
//! comparison hooks) implementations. The hooks live next to what they describe: worker kinds in `oracle`, the wire
//! format in `protocol`, the comparison rule in `compare`, bucketing and the JPEG reference build in `run`, case
//! generators in `driver` (+ `cases`, `pnggen`, `jpeggen`, `internal`), the in-process subject in `subject`.

use crate::compare::compare;
use crate::corpus::repo_root;
use crate::oracle::Kind;
use crate::protocol::{Outcome, Request, Result3};
use crate::run::{self, SubjectKind};
use std::path::PathBuf;
use verimun_diff::driver::Command;
use verimun_diff::oracle::Wire;
use verimun_diff::{Skip, Target};

/// The stb_image target (zero-sized marker type; every hook is an associated function).
pub struct StbImage;

impl Wire for StbImage {
    type Request = Request;
    type Outcome = Outcome;
    type Kind = Kind;

    const ERR_PREFIX: &'static str = "sbh";
    const CRASH_SITE: &'static str = "stb_image.h:";

    fn worker_exe(kind: Kind) -> String {
        kind.exe()
    }
    fn worker_env(kind: Kind) -> Vec<(&'static str, String)> {
        kind.env()
    }
    fn encode(req: &Request) -> Vec<u8> {
        req.encode()
    }
    fn decode(payload: &[u8]) -> Option<Outcome> {
        Outcome::decode(payload)
    }
}

impl Target for StbImage {
    type Subject = SubjectKind;
    /// whether the reference C result came from the scalar (`STBI_NO_SIMD`) build
    type Ref = bool;

    const NAME: &'static str = "stb_image";
    const TRACE_ENV: &'static str = "SB_TRACE";

    fn primary_oracle() -> Kind {
        run::primary_oracle()
    }
    fn subject_worker(subject: SubjectKind) -> Option<Kind> {
        match subject {
            SubjectKind::Core => None,
            SubjectKind::Shim => Some(Kind::Shim),
            SubjectKind::C2rust => Some(Kind::C2rust),
        }
    }
    fn run_in_process(req: &Request) -> Result3 {
        crate::subject::run_core(req)
    }

    fn describe(req: &Request) -> String {
        req.describe()
    }
    fn input(req: &Request) -> &[u8] {
        &req.data
    }

    /// The format family is only checked against the in-process core (the C ABI does not expose it).
    fn compare(c: &Outcome, r: &Outcome, subject: Option<SubjectKind>) -> Vec<String> {
        compare(c, r, subject == Some(SubjectKind::Core))
    }
    fn bucket(req: &Request, c: &Result3) -> String {
        run::bucket(req, c)
    }
    fn pre_compare(req: &Request, c: &Outcome, r: &Outcome) -> Skip {
        run::pre_compare(req, c, r)
    }
    fn post_compare(req: &Request, d: &[String], c: &Outcome, r: &Outcome) -> Option<&'static str> {
        run::post_compare(req, d, c, r)
    }
    fn reason_key(req: &Request, c: &Outcome) -> String {
        run::reason_key(req, c)
    }
    fn describe_clean(req: &Request, r: &Outcome) -> String {
        run::describe_clean(req, r)
    }
    fn reference(runner: &mut run::Runner, req: &Request, primary: Result3) -> (Result3, bool) {
        run::reference(runner, req, primary)
    }
    fn pattern_worker(scalar_ref: bool) -> Option<(&'static str, Kind)> {
        Some(run::pattern_worker(scalar_ref))
    }
    fn on_c_crash(runner: &mut run::Runner, req: &Request, rust: &Outcome, scalar_ref: bool) {
        run::on_c_crash(runner, req, rust, scalar_ref)
    }

    fn repro_root() -> PathBuf {
        repo_root().join("evidence/stb_image/divergences")
    }
    fn commands() -> &'static [Command<StbImage>] {
        &crate::driver::COMMANDS
    }
}
