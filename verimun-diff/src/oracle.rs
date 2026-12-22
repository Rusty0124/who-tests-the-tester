//! Persistent C oracle workers with crash/timeout survival.
//! One worker = one child process speaking the framed protocol (see [`crate::protocol`]); the target's [`Wire`] says
//! which executables exist and how requests and outcomes are encoded.

use crate::protocol::{read_frame, CrashInfo, Result3};
use std::fmt::Debug;
use std::fs::File;
use std::io::{Read, Write};
use std::os::unix::process::ExitStatusExt;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::time::Duration;

/// How a target talks to its oracle workers.
pub trait Wire: Sized + Send + Sync + 'static {
    /// One call into the library under test.
    type Request: Clone + Send + 'static;
    /// Everything observable about one call.
    type Outcome: Clone + Send + 'static;
    /// Oracle worker build variants (sanitizer flavours, SIMD/scalar, the Rust shim behind the C ABI, ...).
    type Kind: Copy + Eq + Debug + Send + 'static;

    /// Prefix of the per-worker stderr capture files in the temp directory.
    const ERR_PREFIX: &'static str;
    /// Substring that marks a stack-trace line inside the C library; used to locate the crash site.
    const CRASH_SITE: &'static str;

    /// Path of the worker executable for `kind`.
    fn worker_exe(kind: Self::Kind) -> String;
    /// Extra environment for the worker process (e.g. sanitizer options).
    fn worker_env(kind: Self::Kind) -> Vec<(&'static str, String)>;
    /// The complete framed request message.
    fn encode(req: &Self::Request) -> Vec<u8>;
    /// Decodes a response payload; `None` = malformed (treated as a protocol crash).
    fn decode(payload: &[u8]) -> Option<Self::Outcome>;
}

/// ASan+UBSan options for a sanitized worker. `malloc_fill_byte` 0 gives the zero-initialised primary oracle; a
/// non-zero pattern gives its twin, whose result differs iff the C reads uninitialised heap memory.
pub fn asan_env(malloc_fill_byte: u8) -> Vec<(&'static str, String)> {
    let common = "allocator_may_return_null=1:detect_leaks=0:max_allocation_size_mb=3072:max_malloc_fill_size=2147483648";
    vec![
        (
            "ASAN_OPTIONS",
            format!("{common}:malloc_fill_byte={malloc_fill_byte}:abort_on_error=0"),
        ),
        ("UBSAN_OPTIONS", "print_stacktrace=1:halt_on_error=1".into()),
    ]
}

pub struct Worker<W: Wire> {
    pub kind: W::Kind,
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<Option<Vec<u8>>>,
    errfile: std::path::PathBuf,
    pub restarts: u32,
    pub timeout: Duration,
}

type Spawned = (Child, ChildStdin, Receiver<Option<Vec<u8>>>);

fn spawn_child<W: Wire>(kind: W::Kind, errfile: &std::path::Path) -> std::io::Result<Spawned> {
    let ef = File::create(errfile)?;
    let mut cmd = Command::new(W::worker_exe(kind));
    for (k, v) in W::worker_env(kind) {
        cmd.env(k, v);
    }
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::from(ef))
        .spawn()?;
    let stdin = child.stdin.take().unwrap();
    let mut stdout = child.stdout.take().unwrap();
    let (tx, rx) = channel();
    std::thread::spawn(move || loop {
        let Some(buf) = read_frame(&mut stdout) else {
            let _ = tx.send(None);
            return;
        };
        if tx.send(Some(buf)).is_err() {
            return;
        }
    });
    Ok((child, stdin, rx))
}

/// Replaces every `0x<hex>` with `*` so identical crashes at different addresses share one signature.
fn strip_addresses(t: &str) -> String {
    let mut o = String::new();
    let b: Vec<char> = t.chars().collect();
    let mut i = 0;
    while i < b.len() {
        if b[i] == '0' && i + 1 < b.len() && b[i + 1] == 'x' {
            i += 2;
            while i < b.len() && b[i].is_ascii_hexdigit() {
                i += 1;
            }
            o.push('*');
        } else {
            o.push(b[i]);
            i += 1;
        }
    }
    o
}

/// Crash classification from a worker's stderr: UBSan, ASan, assert, otherwise the terminating signal.
pub fn diagnose_stderr(
    txt: &str,
    crash_site: &str,
    status: Option<std::process::ExitStatus>,
) -> CrashInfo {
    let first = |pat: &str| {
        txt.lines()
            .find(|l| l.contains(pat))
            .map(|s| s.trim().to_string())
    };
    let site = txt
        .lines()
        .find(|l| l.contains(crash_site) && l.contains('#'))
        .map(|l| l.trim().to_string())
        .or_else(|| {
            txt.lines()
                .find(|l| l.contains(crash_site))
                .map(|l| l.trim().to_string())
        })
        .unwrap_or_default();
    let (kind, head) = if let Some(l) = first("runtime error:") {
        ("ubsan".to_string(), l)
    } else if let Some(l) = first("ERROR: AddressSanitizer") {
        ("asan".to_string(), l)
    } else if let Some(l) = first("Assertion") {
        ("assert".to_string(), l)
    } else {
        let sig = status.and_then(|s| s.signal());
        (
            format!(
                "signal-{}",
                sig.map(|s| s.to_string()).unwrap_or("?".into())
            ),
            txt.lines().next().unwrap_or("").to_string(),
        )
    };
    CrashInfo {
        kind,
        detail: strip_addresses(&format!("{head} @ {site}")),
    }
}

impl<W: Wire> Worker<W> {
    pub fn new(kind: W::Kind, tag: &str) -> std::io::Result<Worker<W>> {
        let errfile = std::env::temp_dir().join(format!(
            "{}_{}_{}_{:?}.err",
            W::ERR_PREFIX,
            std::process::id(),
            tag,
            kind
        ));
        let (child, stdin, rx) = spawn_child::<W>(kind, &errfile)?;
        Ok(Worker {
            kind,
            child,
            stdin,
            rx,
            errfile,
            restarts: 0,
            timeout: Duration::from_secs(60),
        })
    }

    fn restart(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Ok((c, s, r)) = spawn_child::<W>(self.kind, &self.errfile) {
            self.child = c;
            self.stdin = s;
            self.rx = r;
            self.restarts += 1;
        }
    }

    fn diagnose(&mut self, status: Option<std::process::ExitStatus>) -> CrashInfo {
        let mut txt = String::new();
        if let Ok(mut f) = File::open(&self.errfile) {
            let mut b = Vec::new();
            let _ = f.read_to_end(&mut b);
            txt = String::from_utf8_lossy(&b).to_string();
        }
        diagnose_stderr(&txt, W::CRASH_SITE, status)
    }

    pub fn run(&mut self, req: &W::Request) -> Result3<W::Outcome> {
        let msg = W::encode(req);
        if self.stdin.write_all(&msg).is_err() || self.stdin.flush().is_err() {
            let st = self.child.wait().ok();
            let ci = self.diagnose(st);
            self.restart();
            return Result3::Crash(ci);
        }
        match self.rx.recv_timeout(self.timeout) {
            Ok(Some(buf)) => match W::decode(&buf) {
                Some(o) => Result3::Ok(o),
                None => {
                    self.restart();
                    Result3::Crash(CrashInfo {
                        kind: "protocol".into(),
                        detail: "bad response".into(),
                    })
                }
            },
            Ok(None) | Err(RecvTimeoutError::Disconnected) => {
                let st = self.child.wait().ok();
                let ci = self.diagnose(st);
                self.restart();
                Result3::Crash(ci)
            }
            Err(RecvTimeoutError::Timeout) => {
                self.restart();
                Result3::Timeout
            }
        }
    }
}

impl<W: Wire> Drop for Worker<W> {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_file(&self.errfile);
    }
}
