# Environment-failure investigation (2026-10-15): EAGAIN at thread spawn, and the harness thread leak

Question: why did A6b/A6c see `failed to spawn thread: ... Resource temporarily unavailable` (EAGAIN) and `rustc` ICEs, while A6d saw none?
No measured artifact was touched: every experiment below ran in a scratch copy at `~/.cache/leak-test`.

## 1. The harness leaks one thread per timed-out case (code-level finding, confirmed)

`verimun-diff/src/subject.rs:26-45` (`with_time_limit`) says it outright:

> "/** Runs `f` on a fresh thread with `stack_size` bytes of stack and a hard limit of `secs` seconds. A timed-out case is
> reported as `Result3::Timeout`; the stuck thread is leaked (it cannot be killed safely).**"

and `targets/stb_image/harness/src/subject.rs:88-97`:

> `pub const CASE_TIME_LIMIT_SECS: u64 = 20;`
> `if req.data.starts_with(&[0xFF, 0xD8]) && req.op < OP_ZLIB { ... return with_time_limit(CASE_TIME_LIMIT_SECS, 16 << 20, ...) }`

So: a case that hits the 20 s limit costs **one leaked thread with a 16 MiB stack**, and the path only applies to **JPEG-starting inputs**.
A mutant that makes JPEG cases exceed 20 s therefore leaks 16 MiB per case, for every JPEG case in the test.

## 2. Limits measured (all far above plausible use)

- `ulimit -u` (and `ulimit -Hu`) = 252,667; `openclaw-gateway.service` `LimitNPROC` = 252,667
- `openclaw-gateway.service` `TasksMax` = 75,800; its cgroup `pids.max` = 75,800; `user-1000.slice` `TasksMax` = 166,760
- `kernel.threads-max` = 505,334; `kernel.pid_max` = 4,194,304
- `vm.max_map_count` = 1,048,576 (the common default is 65,530, so **not** the cap here)
- `/home` 71 GB free; 0 MCE/EDAC in `dmesg`

## 3. Leak experiments (three, all negative so far)

Scratch copy, `diff_smoke` test `all_family_headers_match_c`, `Threads:` sampled from `/proc/<pid>/status` every 2 s:

| experiment | mutation / change | thread count observed |
|---|---|---|
| 1 | `info.rs:456:11 replace += with *= in strtol10` (an A6d timeout mutant) | flat 14 |
| 2 | `info.rs:523:15 delete ! in pnm_skip_whitespace` (an A6d timeout mutant) | flat 13 |
| 3 | unmutated tree + `CASE_TIME_LIMIT_SECS` forced to 0 (should time out **every** JPEG case) | flat 4 |

Experiment 3 is the decisive negative: if that test reached the time-limited path, the thread count would have climbed by one per JPEG case.
It did not, so `all_family_headers_match_c` is **not** the test that exercises `with_time_limit`. The leak is real in the code but is **not yet
connected to the EAGAIN**; the probe must be re-run against the test that actually feeds JPEG data (`corpus_matches_c` / `truncations_match_c`).

## 4. False-"caught" audit (widened as asked)

- **A6's 1,227 caught rows: 0 logs contain `failed to spawn thread`.** The audit is clean; the 1,235 caught total stands.
- A6b's 6 caught rows: 5 are genuine; **1 is suspect** - `targets/stb_image/core/src/info.rs:427:39: replace - with + in hdr_gettoken`
  failed `corpus_matches_c` with three panicking threads whose only error is the thread-spawn EAGAIN. Needs a clean re-test.
- A6c: 28 of 145 phase logs show thread-spawn failures (all inside the unviable/suspect bucket, not in its 2 caught rows).

## 5. Status

Still **not isolated**. The refined hypothesis is: a mutant that makes JPEG cases exceed the 20 s per-case limit leaks a 16 MiB-stack thread per case;
under four concurrent A6b jobs that becomes memory/thread pressure, and `pthread_create` returns EAGAIN (which is also what a failed stack mapping returns).
tmpfs scratch would worsen it (tmpfs lives in RAM). A full tmpfs alone cannot be the mechanism (that returns ENOSPC).

Next: (a) re-run the leak probe against a test that feeds JPEG data; (b) re-test `info.rs:427:39` in a clean environment; (c) spot-check 3 of the 30 equivalent
classifications by trying to write killing tests; (d) then the generator phase (pre-register -> generators -> differential -> re-run the 107 misses).

## 6. Probe v2 (per-case timeouts counted as a positive control) - capped, not landed

| run | setup | result |
|---|---|---|
| leak5 | `CASE_TIME_LIMIT_SECS = 1`, `generated_and_mutated_jpegs_match_scalar_c` | test runs, 18 threads flat, CPU climbing, **0 `rust subject timeout` records** - the generated JPEG cases are faster than 1 s, so the limit never fires |
| leak4 / leak6 | `CASE_TIME_LIMIT_SECS = 0`, corpus and genjpeg tests | test **aborts in 0.05-0.30 s** with 0 cases run - 0 is not usable (it does not mean "no limit", it breaks the case loop), so the reviewer's caution was right |
| leak7 / leak8 / leak9 | hang mutant + `CASE_TIME_LIMIT_SECS = 1` | cargo-mutants' mutant names do not map 1:1 onto hand-applied text edits: leak7 compiled to E0067 (stale binary then ran), leak8 inherited that broken edit, leak9 restored `info.rs` from the repo and applied `info.rs:455:67 + -> *`, built clean, ran `all_family_headers_match_c` -> **0 timeout records** |

No per-case timeout was observed to fire in any of the runs, so **the leak -> EAGAIN link remains unproven**. The leak itself is a code-level fact (section 1), and a harness that degrades over a long run is a defect regardless, so the investigation is capped here and the fix is registered as
`BENCHMARK.md` **H1** (commit `181605b`). Probe artefact: a correct mutant application is `python3 - <file> <line> <col> <old> <new>` against a **fresh** copy - the scratch copy at `~/.cache/leak-test` has no `.git` (it was created with `--exclude .git`), so `git checkout` cannot revert an edit there.


## 7. Corrections from the review of probe v2 (2026-10-15)

* **"Only A6b/A6c paid for it" was an over-claim.** No per-case timeout has been observed to fire in this harness at all, so nothing has been shown to pay for the leak. The correct statement: the leaky path landed in `fe0452c` and is present in every run since; whether any run hit it is unknown.
* **The leak cannot explain the `rustc` ICEs directly.** Those happen while compiling, in a separate process, before any test runs. A test-thread leak can at most explain the test-phase `failed to spawn thread` errors, or add CPU load to concurrent builds. The two failure classes are recorded separately here and in `BENCHMARK.md` H1.
* **Lesson (tooling):** in probe leak7 a failed build (`E0067`) was followed by a *stale* test binary being run and its output recorded as if it were the experiment. Every probe/verification script must stop when the build fails (`set -e`, or check cargo's exit code before running anything). The false-result pattern this project keeps chasing is exactly this kind of uncontrolled substitute.
* **Lesson (scratch copies):** the scratch copy at `~/.cache/leak-test` was made with `--exclude .git`, so `git checkout -- <file>` silently fails there and a bad edit persists into later runs. Restore files from the real tree (`cp`) instead.

**Run-mechanism notice:** the long runs in this document were launched as `systemd-run --user` transient units before that mechanism was approved (and it was later rejected). Operator ruling 2026-10-16: no re-run, notice only. See `evidence/stb_image/RUN_MECHANISM_NOTICE.md`.
