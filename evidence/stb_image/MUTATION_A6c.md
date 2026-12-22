# A6c: re-test of the 145 mutants A6b left unresolved (2026-10-14)

Pre-registered in `BENCHMARK.md` A6c (commit `ca2078f`) **before** the run.

Command: `CARGO_INCREMENTAL=0 cargo mutants -p stb_image-core --test-package stb_image-harness --test-package stb_image-core --profile fastcheck -j 2 --timeout-multiplier 6 --minimum-test-timeout 730 --build-timeout 900 --re "<145 names>" -o evidence/stb_image/mutants_run_a6c`

Result (3 h; rc=2): 145 tested -> **64 missed, 2 caught, 79 unviable**. Of the 79 unviable, **49 are `rustc` compiler crashes** (infrastructure failure, re-test) and **30 genuinely do not compile** (correctly excluded). 0 timeouts.

## Corrected A6-family picture

| component | count |
|---|---|
| caught in A6 | 1,227 |
| caught in A6b (of the 153) | 6 |
| caught in A6c | 2 |
| **caught total** | **1,235** |
| missed (A6c, re-confirmed; 59 info.rs, 5 formats.rs) | 64 |
| unresolved - compiler crashes | 49 |
| excluded - genuinely non-compiling | 30 |
| timeouts (hung at the full 730 s, so caught per the pre-registered rule) | 2 |

**Scores (both reported; no single headline number):**

- **95.1 %** with the 49 crashes excluded: 1,235 / 1,299 (1,237 / 1,301 counting the 2 timeouts as caught).
- **91.6 %** if every crash were a miss: 1,235 / 1,348 (1,237 / 1,350 with the timeouts).

A6's headline **"0 missed / 100.0 %" is withdrawn** (see A6b correction and `REDTEAM_A6.md`).

## Compiler crashes are not unviable

49 of the 79 unviable are `rustc` **panics** ("compiler unexpectedly panicked") during codegen, at four distinct locations (`rustc_codegen_ssa/src/back/write.rs:1276`, `:1811`, `:1915`, `:2157`). No `SIGSEGV`/signal-11 and **0** MCE/EDAC entries in `dmesg`. They are recorded as infrastructure failures and re-test; they do not shrink the denominator.

## Controls (A6b, 2026-10-14)

- negative control: unmutated tree PASS; positive control: a caught mutant FAIL; the 5 sampled misses all PASS => real misses (clean tree, `CARGO_INCREMENTAL=0`, ~243 s suite).

## Recheck of A6's original 102 unviable

`evidence/stb_image/mutants_a6.log` contains **0** compiler-crash markers, so A6's 102 unviable were not ICEs and A6's denominator was not shrunk by them.

## Open

- The 49 crashes: reproducibility test at `-j 1` (one crashing mutant rebuilt 5x) running, to separate a rustc bug from machine instability.
- The 64 misses: triage with `triage-survivor`. All are in the header functions (`info.rs`, `formats.rs`) where F-3 lived; the header differential's generators are evidently weak for them.
