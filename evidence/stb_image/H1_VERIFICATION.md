# H1 verification (2026-10-15): the per-case timeout no longer leaks a running thread

Pre-registered in `BENCHMARK.md` H1 (commit `181605b`, corrected at `95eb868`). This file records the verification run.

## What changed

| file | change |
|---|---|
| `verimun-diff/src/run.rs` | new `pub const EXIT_CASE_TIMEOUT: i32 = 87;`; in the `Result3::Timeout` arm the runner now prints a `CASE_TIMEOUT` marker (family + case description) and calls `std::process::exit(87)` after recording the timeout, instead of carrying on with a leaked thread |
| `targets/stb_image/harness/src/subject.rs` | test-only hook `case_sleep_hook()`: `SB_CASE_SLEEP_SECS=<n>` sleeps `n` seconds inside every time-limited case, so the timeout path can be exercised on demand. Unset by default; must never be set during a measurement |
| `verimun-diff/src/subject.rs` | doc comment updated: a timed-out thread is still leaked (it cannot be killed safely), so the runner ends the whole run on the first timeout |

## Verification transcript (`/tmp/h1-verify.log`, unit `h1-verify`)

Script guard: `set -euo pipefail`, so a failed build stops the script - the lesson from probe leak7, where a stale binary ran after an `E0067` build failure and its output was recorded as if it were the experiment.

1. `cargo test --no-run --profile fastcheck -p stb_image-harness -p stb_image-core` - builds clean.
2. `cargo test --profile fastcheck -p stb_image-harness --test harness_checks` - **5 passed; 0 failed**.
3. Normal path, no hook: `diff_smoke all_family_headers_match_c` - **PASS, rc=0** (so the change does not alter the ordinary path).
4. Timeout path: `SB_CASE_SLEEP_SECS=30` with the 20 s limit, `diff_smoke generated_and_mutated_jpegs_match_scalar_c`:

```
CASE_TIMEOUT jpeg op=info req_comp=4 flip=false unprem=false iphone=true mode=mem sched=[] aux=0 aux2=0 len=583 | first per-case timeout; ending the run (H1 leaked-thread guard)
CASE_TIMEOUT jpeg op=is16 req_comp=1 flip=true unprem=false iphone=false mode=mem sched=[] aux=0 aux2=0 len=900 | first per-case timeout; ending the run (H1 leaked-thread guard)
hook_rc=87 (expect 87)
```

The process **exits** (`rc=87`) instead of accumulating leaked threads. Note: the driver runs several worker threads, so two cases were already in flight when the first timeout fired; the marker can therefore appear more than once before the exit, and the run ends on the first timeout the runner observes.

## Open observation (not part of H1)

`all_family_headers_match_c` reports PASS in **0.18 s** with `cases: 30_000` (`diff_smoke.rs:11`). That is suspiciously fast for 15,000 header requests across a subprocess oracle, and the A6c triage already found the header differential weak. Worth checking what that test actually compares before its coverage is trusted again - raised here rather than asserted.

**Run-mechanism notice:** the long runs in this document were launched as `systemd-run --user` transient units before that mechanism was approved (and it was later rejected). Operator ruling 2026-10-16: no re-run, notice only. See `evidence/stb_image/RUN_MECHANISM_NOTICE.md`.
