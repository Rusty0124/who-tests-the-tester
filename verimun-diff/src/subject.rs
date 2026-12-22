//! Running the in-process Rust subject safely: panics become crashes, hangs become timeouts.

use crate::protocol::{CrashInfo, Result3};
use std::panic::{catch_unwind, AssertUnwindSafe};

/// Runs `f`; a panic is reported as a `rust-panic` crash (= translation bug) instead of unwinding into the driver.
pub fn catch_panic<O>(f: impl FnOnce() -> O) -> Result3<O> {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(o) => Result3::Ok(o),
        Err(e) => {
            let msg = if let Some(s) = e.downcast_ref::<&str>() {
                s.to_string()
            } else if let Some(s) = e.downcast_ref::<String>() {
                s.clone()
            } else {
                "panic".into()
            };
            Result3::Crash(CrashInfo {
                kind: "rust-panic".into(),
                detail: msg,
            })
        }
    }
}

/// Runs `f` on a fresh thread with `stack_size` bytes of stack and a hard limit of `secs` seconds. A timed-out case is
/// reported as `Result3::Timeout`; the stuck thread is leaked (it cannot be killed safely), so the runner ends the whole
/// run on the first timeout (BENCHMARK H1) rather than leaving it running.
pub fn with_time_limit<O: Send + 'static>(
    secs: u64,
    stack_size: usize,
    f: impl FnOnce() -> Result3<O> + Send + 'static,
) -> Result3<O> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .stack_size(stack_size)
        .spawn(move || {
            let _ = tx.send(f());
        })
        .expect("spawn decode thread");
    match rx.recv_timeout(std::time::Duration::from_secs(secs)) {
        Ok(r) => r,
        Err(_) => Result3::Timeout,
    }
}
