# REPRODUCE.md — run this project on your machine

This is the whole procedure for checking the published numbers on a machine that has never built it. It is written to be followed start to finish without asking anyone anything, and it is expected to expose problems: when it does, that is the useful result. Report where you got stuck, with the raw output.

*What this is:* a differential harness that runs a Rust translation of `stb_image.h` v2.30 against the original C on the same inputs and compares the results, plus a mutation layer that measures how much of that comparison is load-bearing. The evidence is the product; the numbers live in `BENCHMARK.md` and `evidence/`.

## 1. What you need

| | |
|---|---|
| OS | Linux, x86-64 (this has only ever been run on one such machine) |
| CPU / RAM | 12 cores and 64 GB is what the published timings come from; fewer cores works but the mutation runs get much slower |
| Disk | ~7 GB for a built tree, plus **50 GB free on a real disk for mutation scratch**. Do not put scratch on tmpfs - see the failure modes |
| rustc / cargo | **1.99.0**, pinned by `rust-toolchain.toml`; `rustup` is enough |
| clang / LLVM | **23.1.1** - builds the C oracle, its workers and the stated equivalence build |
| python3 | 3.x, standard library only (no pip installs) |
| bash | 5.x (several scripts use `set -euo pipefail`, arrays and process substitution) |

Versions, and why each matters, are in `docs/VERSIONS.md`. If a version differs, say so in your report - the mutation figures in particular are version-sensitive (`cargo-mutants 27.1.0`).

## 2. Build and check, in this order

```
git clone <repo> verimun && cd verimun
make build                      # core, shim, harness - the three Rust crates
tools/check_corpus.sh           # corpus vs its SHA-256 manifest (19 files)
( cd evidence/stb_image/gen_corpus_jpeg_a8b && sha256sum -c SHA256SUMS )  # 400 generated JPEGs
tools/anticheat_selftest.sh     # plants a violation, confirms the anti-cheat check fails on it
mkdir -p build/stb_image/gen_corpus/jpeg
cp evidence/stb_image/gen_corpus_jpeg_a8b/*.jpg build/stb_image/gen_corpus/jpeg/
test "$(find build/stb_image/gen_corpus/jpeg -maxdepth 1 -name '*.jpg' | wc -l)" -eq 400
make verify-quick               # anti-cheat, corpus, rustfmt, clippy, the test suite, the differential, the report
make interop                    # Rust shim vs original C on the fixed corpus
make report                     # regenerates report/index.html + MORNING.md from evidence/
```

The 400 generated JPEGs used by the freeze are committed under `evidence/stb_image/gen_corpus_jpeg_a8b/` with `SHA256SUMS`. They were produced by `target/fastcheck/sbdiff writejpegs --seed 77 --cases 400` at `a199401f^` (`b433242`), not by the freeze code; a clean clone gets them from git.

`make verify` is the same pipeline without `--quick` (it also does the heavier evidence runs). `make workers` builds the C oracle workers, which `interop`, `threaded`, `upstream-tests` and `demo` need.

### Expected results and how long each takes

| command | expected | measured |
|---|---|---|
| `make build` | succeeds | seconds if cached, 1-3 min cold |
| `tools/check_corpus.sh` | `check_corpus: ok (19 files, sha256 verified)` | <1 s |
| `( cd evidence/stb_image/gen_corpus_jpeg_a8b && sha256sum -c SHA256SUMS )` | `400 files, OK` | <1 s |
| `tools/anticheat_selftest.sh` | planted violation -> exit 1; clean tree -> exit 0 | ~30 s |
| the test suite inside `make verify-quick` | `14 passed; 0 failed` | **262.61 s** |
| `make interop` | 683 of 683 supported files byte-identical | minutes |
| `make report` | `criteria: 14 pass, 3 fail, 4 not run`, 6 sections STALE at the freeze start | seconds |

The three FAILs and four not-runs are expected at the freeze start and are explained in `BENCHMARK.md`; the freeze (amendment A8) exists to resolve them. A reproducer should see the **same** pass/fail pattern, not a better or worse one.

### Heavier runs, if you want to go further

| run | cost | evidence |
|---|---|---|
| JPEG differential to 1,000,000 generated cases | **251 s** | `evidence/stb_image/jpeg_gen1m.jsonl` |
| PNG differential to 1,000,000 generated cases | not yet run to 1M (99,138 at the freeze start) | `evidence/stb_image/diff_run.jsonl` |
| mutation of one file | 109 mutants took **2 h** at `-j 2` (about 66 s per mutant) | `evidence/stb_image/mutants_a6f.log` |
| full-core mutation, ~2,700 mutants | estimate **10-14 h** at `-j 2` | - |
| 30-minute fuzz per family | 30 min each | `evidence/stb_image/fuzz_*.log` |

## 3. What "reproduced" means here

Compare **counts and lists, not timings**: cases generated, cases compared, divergences, Rust panics, caught/missed/timeout/unviable per mutation run, and the survivor lists. Timings are machine-dependent and are reported separately.

Two things are allowed to differ, and must be reported if they do:

1. **A `rustc` panic is an infrastructure failure, never "unviable".** Under memory or thread pressure the compiler itself can panic in codegen; when that happens the mutant is re-tested, not excluded.
2. **A hanging mutant.** A case or a run can exceed its limit. The harness ends the run on the first per-case timeout with a `CASE_TIMEOUT` marker and exit code 87 (`BENCHMARK.md` H1); mutation runs treat a hang at the full timeout as caught, and that is stated wherever a score appears.

## 4. Failure modes you are likely to hit

These are the ones that cost us days, listed so they cost you minutes:

* **Scratch on tmpfs.** `/tmp` is tmpfs on the machine these numbers come from; a mutation campaign that builds a whole workspace per job inside tmpfs can exhaust memory and produce compiler panics. Use a disk-backed `TMPDIR` (e.g. `~/.cache/verimun-scratch`).
* **A long run as a child of an interactive session.** It dies when the session is torn down, mid-mutant, and the partial output is not a score. Launch long runs from a terminal you keep open, or accept restarting them - the rules here forbid systemd/cron/services, so there is no daemon to hand them to.
* **A stale binary after a failed build.** If a build fails and a script runs the previous binary anyway, the output looks like a real result. Every script here is supposed to stop on a failed build; if you find one that does not, that is a bug worth reporting.
* **The anti-cheat check needs its mode bit.** `tools/verify_anticheat.sh` must be executable, or `make verify` fails its first step with `Permission denied`. It was committed as `100644` for three days; fixed 2026-10-16.
* **`make verify-quick` is not quick: expect ~2-2.5 h, and that is measured, not a stall.** It contains two truncation sweeps with a 3-hour budget each (`timeout 10800`). The shim sweep was timed on 2026-10-17: **2.6M compared, 0 divergences, 0 Rust panics, 5,571 C crashes all classified `ub_crash_rust_equals_plain_scalar_build`, 3,636 s wall against ~200 s of CPU**. That is ~0.65 s per crash, consistent with the oracle worker being respawned after each UBSan abort - a cost to investigate after the freeze, not a defect to fix under it. On 2026-10-15 a run was killed by its own 90-minute wrapper timeout during this sweep and looked stalled; it was not. Time a suspect step with `time` before calling it a hang.

## 5. What to send back

1. The versions from `docs/VERSIONS.md` that differ on your machine.
2. The output of `tools/check_corpus.sh`, `tools/anticheat_selftest.sh`, and `make verify-quick` (or where it stopped).
3. For any number that differs from `BENCHMARK.md`, the two numbers and the file you compared.
4. Anything that looked wrong, unclear or missing in this document - that is the most valuable part of the report.

Corrections and gaps in this file are themselves findings. A reproduction that finds nothing is still worth reporting: it means a claim survived contact with a machine that did not build it.
