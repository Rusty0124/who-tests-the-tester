# A7: differential fuzzing (criterion 4) - 2026-10-13

- Command: `tools/fuzz.sh stb_image 30 2` (>= 30 min per family, families concurrent, 2 forks each; criterion 4).
- This run's logs: `evidence/stb_image/fuzz_png_a7_20261013.log`, `evidence/stb_image/fuzz_jpeg_a7_20261013.log`.
  The canonical `evidence/stb_image/fuzz_fuzz_{png,jpeg}.log` are the committed versions, restored after this run because they are not listed in `.claude/regenerated.txt` (evidence-overwrite rule).

## Result

| target | wall time | execs | oom | timeout | crash | artifacts |
|---|---|---|---|---|---|---|
| fuzz_png | 1,814 s (30.2 min) | 14,577,985 | 0 | 0 | 0 | 0 |
| fuzz_jpeg | 1,826 s (30.4 min) | 1,354,307 | 1 | 1 | 0 | 4 |

- Divergences: **none** (no divergence/panic/ERROR records in either log).
- The JPEG 1 OOM is the same class as the previously triaged large-dimension progressive-JPEG OOM (`JPEG_STATUS.md`); artifacts are under `build/stb_image_fuzz_artifacts/`.
- Criterion 4 (>= 30 min per family, concurrent, per-target executions reported): met. Zero crashes, zero divergences.

## Disclosure

- `fuzz_summary.json` was inadvertently reverted to its committed (2026-10-09) content by the evidence-restore step, so it does **not** reflect this run. The numbers above are read directly from the dated logs. `fuzz_summary_p3.json` is untouched.
