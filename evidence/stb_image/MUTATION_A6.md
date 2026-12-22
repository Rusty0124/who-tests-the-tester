# A6: mutation testing of jpeg.rs, info.rs and formats.rs (2026-10-13)

Pre-registered in `BENCHMARK.md` A6 (commit `6fa03a4`) before the run, including the saved `--list` output.

- Command: `cargo mutants -p stb_image-core --test-package stb_image-harness --test-package stb_image-core --profile fastcheck -j 4 --timeout-multiplier 6 --minimum-test-timeout 90 --file targets/stb_image/core/src/jpeg.rs --file targets/stb_image/core/src/formats.rs --file targets/stb_image/core/src/info.rs -o evidence/stb_image/mutants_run_a6`
- Baseline gate: the full harness test suite passed on the unmutated tree before the run.
- Registered `--list` count (saved): `evidence/stb_image/mutants_list_a6.txt` = 1,482 (jpeg.rs 1,111; info.rs 291; formats.rs 80).
- Log: `evidence/stb_image/mutants_a6.log`. Outcomes: `evidence/stb_image/mutants_run_a6/mutants.out/`.

## Correction (2026-10-13, red-team - see REDTEAM_A6.md)

The `missed = 0` / `100.0 %` result below is **withdrawn**: the per-mutant timeout was 90 s while the unmutated suite takes ~243 s, so undetected mutants timed out instead of being recorded as missed. Honest bound: **at least 88.9 %** (1,227 caught / 1,380), 153 unresolved. A re-run with `timeout >= 3 x T` is required to claim more. Red-team report: `evidence/stb_image/REDTEAM_A6.md`.

## Result (70 minutes; rc=3, which cargo-mutants uses for **timeouts** - rc=2 is the missed-mutants outcome)

| outcome | count |
|---|---|
| caught | 1,227 |
| missed | **0** |
| timeout | 153 |
| unviable | 102 |
| **total tested** | **1,482** |

Scores: **100.0 %** with timeouts counted as caught (1380/1380); **100.0 %** with timeouts excluded (1227/1227); 88.9 % if timeouts count as missed (1227/1380).

## Notes

- Zero survivors: `missed.txt` is empty.
- 153 timeouts (10.3 %) - a mutant that makes the harness hang is recorded as TIMEOUT; under the project's A3 convention timeouts count as caught. The 88.9 % timeouts-as-missed figure is the conservative bound.
- The registered `--list` output is saved, closing the audit gap that A3/M6/B4/B10 flagged.
