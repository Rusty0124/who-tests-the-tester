//! The generic machinery against a toy target with no C library behind it: `cat` is the "C oracle" (it echoes the
//! framed request, so the outcome is the input), `false` is a worker that always crashes, and the in-process subject is
//! either the identity (correct) or the identity with a planted bug.
use verimun_diff::compare::{compare_outside_uninit, Observed};
use verimun_diff::driver::{all_subjects, run_cmd, Command, Job, Opts};
use verimun_diff::oracle::{Wire, Worker};
use verimun_diff::protocol::{frame, Result3};
use verimun_diff::run::Runner;
use verimun_diff::{Skip, Target};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
struct Out(Vec<u8>);

impl Observed for Out {
    fn bytes(&self) -> &[u8] {
        &self.0
    }
    fn bytes_mut(&mut self) -> &mut [u8] {
        &mut self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Echo,
    Crash,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Subject {
    Correct,
    /// corrupts the first byte of every input that starts with `X`
    Buggy,
    /// the echo worker as the subject
    Process,
}

struct Mock;

impl Wire for Mock {
    type Request = Vec<u8>;
    type Outcome = Out;
    type Kind = Kind;
    const ERR_PREFIX: &'static str = "verimun_mock";
    const CRASH_SITE: &'static str = "mock.c:";
    fn worker_exe(kind: Kind) -> String {
        match kind {
            Kind::Echo => "cat".into(),
            Kind::Crash => "false".into(),
        }
    }
    fn worker_env(_: Kind) -> Vec<(&'static str, String)> {
        vec![]
    }
    fn encode(req: &Vec<u8>) -> Vec<u8> {
        frame(req.clone())
    }
    fn decode(payload: &[u8]) -> Option<Out> {
        Some(Out(payload.to_vec()))
    }
}

fn identity(req: &[u8]) -> Out {
    Out(req.to_vec())
}

fn buggy(req: &[u8]) -> Out {
    let mut v = req.to_vec();
    if v.first() == Some(&b'X') {
        v[0] = b'Y';
    }
    Out(v)
}

fn mock_cases(_: &Job<Mock>, t: usize, r: &mut Runner<Mock>) {
    for i in 0..10u8 {
        r.check(&vec![b'a' + i, t as u8]);
    }
    r.check(&b"X marks a planted bug".to_vec());
    r.check(&b"SKIP me".to_vec());
}

static COMMANDS: [Command<Mock>; 2] = [
    Command {
        name: "mock",
        applies: all_subjects,
        work: mock_cases,
    },
    Command {
        name: "in_process_only",
        applies: |s| s != Subject::Process,
        work: mock_cases,
    },
];

impl Target for Mock {
    type Subject = Subject;
    type Ref = ();
    const NAME: &'static str = "mock";
    const TRACE_ENV: &'static str = "VERIMUN_MOCK_TRACE";
    fn primary_oracle() -> Kind {
        Kind::Echo
    }
    fn subject_worker(s: Subject) -> Option<Kind> {
        (s == Subject::Process).then_some(Kind::Echo)
    }
    fn run_in_process(req: &Vec<u8>) -> Result3<Out> {
        // the subject kind is not passed in-process; the planted bug is selected by thread-local state below
        SUBJECT.with(|s| match s.get() {
            Subject::Buggy => Result3::Ok(buggy(req)),
            _ => Result3::Ok(identity(req)),
        })
    }
    fn describe(req: &Vec<u8>) -> String {
        format!("len={}", req.len())
    }
    fn input(req: &Vec<u8>) -> &[u8] {
        req
    }
    fn compare(c: &Out, r: &Out, _: Option<Subject>) -> Vec<String> {
        if c == r {
            vec![]
        } else {
            vec![format!("data c={:?} rust={:?}", c.0, r.0)]
        }
    }
    fn bucket(_: &Vec<u8>, _: &Result3<Out>) -> String {
        "all".into()
    }
    fn pre_compare(req: &Vec<u8>, _: &Out, _: &Out) -> Skip {
        if req.starts_with(b"SKIP") {
            Skip::UnsupportedCounted("skipped_by_plugin")
        } else {
            Skip::No
        }
    }
    fn reason_key(_: &Vec<u8>, _: &Out) -> String {
        "<success>".into()
    }
    fn describe_clean(_: &Vec<u8>, r: &Out) -> String {
        format!("clean {} bytes", r.0.len())
    }
    fn pattern_worker(_: ()) -> Option<(&'static str, Kind)> {
        Some(("p", Kind::Echo))
    }
    fn repro_root() -> PathBuf {
        std::env::temp_dir().join(format!("verimun_mock_repro_{}", std::process::id()))
    }
    fn commands() -> &'static [Command<Mock>] {
        &COMMANDS
    }
}

thread_local! {
    static SUBJECT: std::cell::Cell<Subject> = const { std::cell::Cell::new(Subject::Correct) };
}

fn opts(subject: Subject) -> Opts<Subject> {
    Opts {
        subject,
        cases: 0,
        seed: 1,
        threads: 2,
        label: format!("{subject:?}"),
        pattern_every: 1,
    }
}

#[test]
fn worker_round_trips_frames() {
    let mut w = Worker::<Mock>::new(Kind::Echo, "rt").unwrap();
    for msg in [vec![], vec![1, 2, 3], vec![7; 100_000]] {
        match w.run(&msg) {
            Result3::Ok(o) => assert_eq!(o.0, msg),
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(w.restarts, 0);
}

#[test]
fn crashing_worker_is_reported_and_restarted() {
    let mut w = Worker::<Mock>::new(Kind::Crash, "crash").unwrap();
    for _ in 0..3 {
        assert!(matches!(w.run(&vec![1]), Result3::Crash(_)));
    }
    assert_eq!(w.restarts, 3);
}

#[test]
fn correct_subject_has_no_divergences() {
    for subject in [Subject::Correct, Subject::Process] {
        let s = run_cmd::<Mock>(&opts(subject), "mock", Arc::new(vec![]));
        let t = s.total();
        assert_eq!(t.cases, 2 * 12, "{subject:?}");
        assert_eq!(t.compared, 2 * 11, "{subject:?}");
        assert_eq!(t.unsupported, 2, "{subject:?}");
        assert_eq!(s.counters["skipped_by_plugin"], 2);
        assert_eq!(t.divergences, 0, "{subject:?}: {:?}", s.divergence_samples);
        assert_eq!(
            t.pattern_sampled,
            2 * 11,
            "pattern_every=1 samples every clean case"
        );
        assert_eq!(t.uninit_dep, 0);
    }
}

#[test]
fn planted_bug_is_a_divergence_not_an_uninit_exclusion() {
    let o = opts(Subject::Buggy);
    let s = verimun_diff::driver::parallel::<Mock, _>(&o, "buggy", |t, r| {
        SUBJECT.with(|s| s.set(Subject::Buggy));
        mock_cases(
            &Job {
                opts: opts(Subject::Buggy),
                corpus: Arc::new(vec![]),
            },
            t,
            r,
        );
    });
    let t = s.total();
    assert_eq!(t.divergences, 2, "{:?}", s.divergence_samples);
    assert_eq!(
        t.c_uninit, 0,
        "the echo oracle is deterministic: nothing may be excluded"
    );
    assert!(s.divergence_samples[0].contains("data c="));
    let _ = std::fs::remove_dir_all(Mock::repro_root());
}

#[test]
fn command_subject_filter_and_registry() {
    let s = run_cmd::<Mock>(&opts(Subject::Process), "in_process_only", Arc::new(vec![]));
    assert_eq!(s.total().cases, 0);
}

#[test]
fn uninit_exclusion_only_masks_bytes_where_c_builds_disagree() {
    let cmp = |a: &Out, b: &Out| Mock::compare(a, b, None);
    let zero = Out(vec![1, 0, 3]);
    let pattern = Out(vec![1, 9, 3]);
    let (rest, masked) = compare_outside_uninit(&zero, &pattern, &Out(vec![1, 5, 3]), cmp);
    assert!(rest.is_empty());
    assert_eq!(masked, 1);
    let (rest, _) = compare_outside_uninit(&zero, &pattern, &Out(vec![2, 5, 3]), cmp);
    assert!(!rest.is_empty());
    let (rest, masked) = compare_outside_uninit(&zero, &pattern, &Out(vec![1, 5]), cmp);
    assert!(!rest.is_empty());
    assert_eq!(masked, 0);
}
