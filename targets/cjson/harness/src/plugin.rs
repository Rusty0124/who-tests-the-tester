//! `cJSON` as a `verimun-diff` plug-in: the [`Wire`] (worker protocol and builds) and [`Target`] (subjects, cases,
//! comparison hooks) implementations. The hooks live next to what they describe: worker kinds in `oracle`, the wire
//! format in `protocol`, the comparison rule in `compare`, bucketing and the reference build in `run`, case generators
//! in `driver` (+ `gen`), the in-process subject in `subject`.

use crate::compare::compare;
use crate::corpus::repo_root;
use crate::oracle::Kind;
use crate::protocol::{Outcome, Request, Result3};
use crate::run::{self, SubjectKind};
use verimun_diff::driver::Command;
use verimun_diff::oracle::Wire;
use verimun_diff::{Skip, Target};
use std::path::PathBuf;

/// The cJSON target (zero-sized marker type; every hook is an associated function).
pub struct CJson;

impl Wire for CJson {
    type Request = Request;
    type Outcome = Outcome;
    type Kind = Kind;

    const ERR_PREFIX: &'static str = "cjh";
    const CRASH_SITE: &'static str = "cJSON.c:";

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

impl Target for CJson {
    type Subject = SubjectKind;
    type Ref = ();

    const NAME: &'static str = "cjson";
    const TRACE_ENV: &'static str = "CJ_TRACE";

    fn primary_oracle() -> Kind {
        Kind::AsanZero
    }
    fn subject_worker(subject: SubjectKind) -> Option<Kind> {
        match subject {
            SubjectKind::Core => None,
            SubjectKind::Shim => Some(Kind::Shim),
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

    fn compare(c: &Outcome, r: &Outcome, _subject: Option<SubjectKind>) -> Vec<String> {
        compare(c, r)
    }
    fn bucket(req: &Request, c: &Result3) -> String {
        run::bucket(req, c)
    }
    fn pre_compare(req: &Request, c: &Outcome, r: &Outcome) -> Skip {
        run::pre_compare(req, c, r)
    }
    fn reason_key(req: &Request, c: &Outcome) -> String {
        run::reason_key(req, c)
    }
    fn describe_clean(req: &Request, r: &Outcome) -> String {
        run::describe_clean(req, r)
    }
    fn reference(runner: &mut run::Runner, req: &Request, primary: Result3) -> (Result3, ()) {
        run::reference(runner, req, primary)
    }
    fn pattern_worker(_: ()) -> Option<(&'static str, Kind)> {
        Some(("p", Kind::AsanPattern))
    }

    fn repro_root() -> PathBuf {
        repo_root().join("evidence/cjson/divergences")
    }
    fn commands() -> &'static [Command<CJson>] {
        &crate::driver::COMMANDS
    }
}
