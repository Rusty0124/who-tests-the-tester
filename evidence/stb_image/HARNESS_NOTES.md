# Harness notes (Phase 3, T1)

## Uninitialised-C-memory exclusions fail closed (REVIEW.md red team #1, item 9)

**Before.** When the Rust result differed from the primary C oracle (`AsanZero`: sanitised, zero-initialised memory), the
harness ran the pattern-initialised C build (`AsanPattern` / `NoSimdPattern`). If the two C builds disagreed anywhere,
the whole case was counted as `c_uninit` and skipped. A mutant that changed Rust output on such an input in *any* way
(wrong dimensions, wrong return value, wrong pixels everywhere) survived.

**Now** (`compare::compare_outside_uninit`, used in `Runner::check`):
* *Positive evidence* for an exclusion: the zero-initialised and the pattern-initialised C builds return different
  results for the same request. Nothing else qualifies. If the pattern worker cannot be spawned or crashes, nothing is excluded.
* Only the pixel bytes **at the positions where those two C results differ** are excluded. Their C value is
  unspecified, so no deterministic reference exists for them; that is the only class of byte that is not checked.
* Everything else is still compared against the zero-initialised C result: the family, `null_result`, `x`, `y`, `comp`,
  `ret`, the failure reason, `src_pos`, the pixel count and every pixel byte outside the mask. If the pixel buffers of the
  two C builds and Rust differ in length, there is no positional evidence and nothing is excluded.
* A case whose divergence is fully explained is counted in `c_uninit`; the number of excluded bytes is the counter
  `c_uninit_excluded_bytes`. A case where the C is uninit-dependent but Rust also differs elsewhere is a divergence and is
  counted in `c_uninit_but_rust_differs_elsewhere`. `sbdiff` prints `c_uninit` per run (JSON and table); counters are in its stats.
* Residual blind spot, by construction: a mutant that changes Rust output only on bytes where the C is
  nondeterministic cannot be detected, because there is no correct value to compare with.
* Tests: `tests/harness_checks.rs::uninit_exclusion_is_limited_to_the_uninitialised_bytes` (a wrong Rust byte, a wrong
  scalar field and a wrong length on an uninit-dependent case are all reported).

## Other T1 changes
* `driver::parallel` joins with `join_all`: a worker thread panic now fails the run with its message (tests:
  `panicking_worker_thread_fails_the_run`, `panic_inside_driver_parallel_fails_the_run`).
* `run::translated` is derived from `stb_image_core::Family::translated` through the `FAMILIES` table; the test
  `translated_matches_core_family_table` fails if the wire codes, names or the translated set ever disagree.
