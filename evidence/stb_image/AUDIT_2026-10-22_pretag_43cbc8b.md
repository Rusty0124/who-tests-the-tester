# Evidence audit, pre-tag (v0.1-evidence candidate)

- Audited revision: `origin/main` at `43cbc8b87eb33a5768a7e22f5b4f0d9e25872dde` (0d8a35f5 plus operator commit 43cbc8b8, which changes only docs/morning_static.json and MORNING.md); freeze commit `c1f6472639cda163fa03d142c1eae81efd70351d` (`evidence/stb_image/FREEZE_COMMIT`).
- Method: fresh `git clone` into /tmp, no `build/` directory, no `<the builder's home directory>` paths. `python3 -I tools/report.py --check` gives `A8 gate: PASS (all 15 computed sections CURRENT)`. Regenerating with `tools/readme_gen.py` and `tools/report.py --morning` leaves README.md, MORNING.md and report/index.html byte-identical (`git status` empty). Every value below was recomputed from the raw file named, using a separate script, not the generators.
- Freshness: the report's rule. CURRENT means the producing step's marker exists at key `9e4cd11dc74f`, the frozen key recomputes, every file the section reads is unchanged since the marker commit, and the extra measured paths are unchanged since c1f6472 (bench tools since 535638f). The only exceptions are two blobs, pinned by id. "not gated" means the number is not in any A8 section: metadata, history, or an external fact.
- Paths are under `evidence/stb_image/` unless stated.

## README.md

| # | line | claim | source | recomputed | freshness | match |
|---|---|---|---|---|---|---|
| 1 | 3 | stb_image.h v2.30 | targets/stb_image/upstream/stb_image.h line 1 | yes: v2.30 | not gated (metadata) | yes |
| 2 | 3 | upstream commit 2c980bb | targets/stb_image/upstream/UPSTREAM_SHA | yes: 2c980bb | not gated (metadata) | yes |
| 3 | 9 | C-ABI shim of 43 symbols | abi_inventory.txt | yes: 43 | not gated (pre-freeze inventory; shim unchanged since c1f6472) | yes |
| 4 | 13 | 300 fixed files + 400 generated JPEGs | a8b_interop/interop.txt | yes: files=700, 400 gen_corpus/jpeg lines, 300 others | CURRENT (interop) | yes |
| 5 | 13 | (2026-10-20) | a8_logs/interop-20261020-123149.log | yes: 2026-10-20 | CURRENT (interop) | yes |
| 6 | 13 | 683 of 683 byte-identical | a8b_interop/interop.txt | yes: byte-identical=683, different=0 | CURRENT (interop) | yes |
| 7 | 14 | 2,725 registered | mutants_run_a8b/mutants.out/{caught,missed,timeout,unviable}.txt | yes: 2,725 | CURRENT (mutation) | yes |
| 8 | 14 | 2,357 caught, 141 missed, 26 hangs, 201 unviable | same | yes: 2,357 / 141 / 26 / 201 | CURRENT (mutation) | yes |
| 9 | 14 | raw 94.41 / 94.36 / 93.38 | same (testable 2,524) | yes: 2,383/2,524; 2,357/2,498; 2,357/2,524 | CURRENT (mutation) | yes |
| 10 | 14 | equivalents-out 94.64 / 94.58 / 93.61 | same + a8b_triage.json (equivalent=6) | yes | CURRENT (mutation) | yes |
| 11 | 14 | 117 real gap, 6 equivalent, 23 untestable, 21 unconfirmed | a8b_triage.json | yes: 117 / 6 / 23 / 21 | CURRENT (mutation) | yes |
| 12 | 14 | 10/30 prior wrong-call rate | literal in tools/a8b_score.py:50; origin MUTATION_A6f.md / TRIAGE_A6F.md | literal, value verified against tools/a8b_score.py (prior_calls=30, prior_disproven=10) | not gated (A6 history) | yes |
| 13 | 15 | PNG a13b 1,011,414 compared, 0 divergences, 0 unsupported, 1,011,414 cases | png_gen1m_a13b.jsonl (family png) | yes | CURRENT (diff_png) | yes |
| 14 | 16 | JPEG a13b 1,010,145 compared, 0 divergences, 32 unsupported, 1,010,177 cases | jpeg_gen1m_a13b.jsonl (family jpeg) | yes | CURRENT (diff_jpeg) | yes |
| 15 | 18 | 30 min per family | a8b_fuzz_png.log, a8b_fuzz_jpeg.log | yes: fuzzed 1,812 s / 1,814 s | CURRENT (fuzz_png, fuzz_jpeg) | yes |
| 16 | 18 | PNG 13,621,623 execs, 0 crashes, 0 OOM, cov 1846 | a8b_fuzz_png.log (last status line) | yes | CURRENT (fuzz_png) | yes |
| 17 | 18 | JPEG 2,920,253 execs, 0 crashes, 2 OOM, cov 2110 | a8b_fuzz_jpeg.log (last status line) | yes | CURRENT (fuzz_jpeg) | yes |
| 18 | 19 | PNG speed median 1.23x, n=14, 3 over 1.5x | a8b_speed_r4/bench.after.json | yes: median 1.2306, n=14, 3 over | CURRENT (bench) | yes |
| 19 | 20 | 361 files; core/noSIMD 1.38, core/SSE2 1.52, shim/noSIMD 1.41, shim/SSE2 1.57 | a8b_speed_r4/jpeg.json summary.overall | yes: 1.3796 / 1.5233 / 1.4068 / 1.5698 | CURRENT (jpeg_speed) | yes |
| 20 | 20 | real n=2 (1.00/1.39), generated n=359 (1.38/1.52), 43 skipped | a8b_speed_r4/jpeg.json summary.groups, skipped | yes: 1.0013 / 1.3877; 1.3804 / 1.5244; 43 | CURRENT (jpeg_speed) | yes |
| 21 | 21 | OOM replay: C and Rust both outofmem | oom_replay_a13.txt | yes: both lines `reason=Some("outofmem")`, fam=5 | CURRENT (oom) | yes |
| 22 | 22 | 647 shim passes of 675 C passes; 28 unsupported; 0 shim failures | a8b_upstream_r2/upstream_{c,shim}_cases.tsv (via evidence_lib.upstream_summary) | yes: 647 / 675 / 28 / 0 | CURRENT (upstream) | yes |
| 23 | 23 | SELFTEST PASS; clippy 0 warnings | a8b_lint.txt | yes: SELFTEST PASS, 0 warning lines (clippy -q output empty) | CURRENT (anticheat, clippy) | yes |
| 24 | 28 | 56 of 404 JPEG files differ; max 255; shape 0; UB 13, 11 also differ | a8b_speed_r2/sse2_magnitude_gcc_20261020_122005.txt | yes | CURRENT (simd) | yes |
| 25 | 35 | 13 C asserts excluded | jpeg_gen1m_a13b.jsonl (family ?: c_crash=13; crash_signature count 13) | yes: 13 | CURRENT (diff_jpeg) | yes |
| 26 | 35 | 31 cb_prefix_took_untranslated_loader | jpeg_gen1m_a13b.jsonl counter | yes: 31 | CURRENT (diff_jpeg) | yes |
| 27 | 35 | A6 history 30 calls, 10 disproven | literal; MUTATION_A8B.md, tools/a8b_score.py:50 | literal, value verified against tools/a8b_score.py | not gated (A6 history) | yes |
| 28 | 35 | pre-freeze A10: 273 divergences in 991,566 compared | png_gen1m.jsonl (family png); quoted in divergences.md | yes: 273 / 991,566 | not gated (pre-freeze history, labelled as such) | yes |
| 29 | 35 | slow-unit C 0.179 s vs Rust 0.486 s | fuzz_a8b_measurements.json results[slow-unit].timing.{c,core}.user_s | literal, value verified against fuzz_a8b_measurements.json (user CPU seconds) | CURRENT (fuzz_jpeg) | yes |
| 30 | 39 | #2012, #2013; reported 2026-10-12; no reply as of 2026-10-15 | none in evidence/ (FINDINGS.md, hand-written) | no: external fact, not checkable here | not gated | untraced (external; see caveats) |
| 31 | 44 | 300-file fixed corpus plus 400 generated JPEGs | a8b_interop/interop.txt | yes: 300 / 400 | CURRENT (interop) | yes |
| 32 | 48 | about 2.00x peak RSS; 2.66 vs 1.33 GiB; 1.74 vs 0.87 GiB | fuzz_a8b_measurements.json (no_cap rss_mib 2728.1 / 1365.5 / 1780.4 / 891.6) | literal, value verified against fuzz_a8b_measurements.json: 2.66 / 1.33 / 1.74 / 0.87 GiB, ratios 1.998 / 1.997 | CURRENT (fuzz_jpeg) | yes |
| 33 | 48 | under the 6 GB cap | fuzz_a8b_measurements.json method.cap (RLIMIT_AS 6144 MiB) | literal, value verified (6144 MiB = 6 GiB) | CURRENT (fuzz_jpeg) | yes |

## MORNING.md

| # | line | claim | source | recomputed | freshness | match |
|---|---|---|---|---|---|---|
| 34 | 1 | 17 pre-registered checks pass, 0 FAIL, 3 not yet run | report.py criteria over the files above | yes: report --check prints 17 / 0 / 3 | CURRENT (all 15 sections) | yes |
| 35 | 5 | png 1,011,414 vs C, 0 divergences; 1,011,414 generated | png_gen1m_a13b.jsonl | yes | CURRENT (diff_png) | yes (column header "corpus+mutations" is inaccurate; see caveats) |
| 36 | 5 | png interop 279/279 | a8b_interop/interop.txt (family png) | yes: 279 / 279 | CURRENT (interop) | yes |
| 37 | 5 | png fuzz 30 min, 13,621,623 execs, 0 crashes, 0 oom | a8b_fuzz_png.log | yes | CURRENT (fuzz_png) | yes |
| 38 | 5 | png median 1.23x (n=14) | a8b_speed_r4/bench.after.json | yes | CURRENT (bench) | yes |
| 39 | 6 | jpeg 1,010,145 vs C, 0 divergences; 1,010,145 | jpeg_gen1m_a13b.jsonl | yes | CURRENT (diff_jpeg) | yes |
| 40 | 6 | jpeg interop 404/404 | a8b_interop/interop.txt (family jpeg) | yes: 404 / 404 | CURRENT (interop) | yes |
| 41 | 6 | jpeg fuzz 30 min, 2,920,253 execs, 0 crashes, 2 oom | a8b_fuzz_jpeg.log | yes | CURRENT (fuzz_jpeg) | yes |
| 42 | 6 | jpeg median 1.38x vs NO_SIMD, 1.52x vs SSE2 (n=361) | a8b_speed_r4/jpeg.json | yes | CURRENT (jpeg_speed) | yes |
| 43 | 15 | core unsafe 0; clean tree exit 0, planted violation exit 1 | a8b_lint.txt | yes: `clean tree exit=0 ; planted violation exit=1` | CURRENT (anticheat) | yes |
| 44 | 15 | shim unsafe items 73, 410 lines, 0 missing | unsafe_map_a8b.json | yes: 73 / 410 / 0 | CURRENT (unsafe) | yes |
| 45 | 16 | 647 of the 647 C-passing translated cases; 28 unsupported | a8b_upstream_r2 tsv | yes: 675 − 28 = 647, shim pass 647 | CURRENT (upstream) | yes |
| 46 | 17 | 56 of 404 differ; max 255; shape 0; UB 13, 11 also differ | a8b_speed_r2/sse2_magnitude_gcc_20261020_122005.txt | yes | CURRENT (simd) | yes |
| 47 | 18 | 13 C assertions excluded; 31 cb_prefix | jpeg_gen1m_a13b.jsonl | yes: 13 / 31 | CURRENT (diff_jpeg) | yes |
| 48 | 18 | A6 history 30 calls, 10 disproven | literal; tools/a8b_score.py:50 | literal, value verified against tools/a8b_score.py | not gated (A6 history) | yes |
| 49 | 18 | slow-unit C 0.179 s vs Rust 0.486 s | fuzz_a8b_measurements.json timing.user_s | literal, value verified against fuzz_a8b_measurements.json | CURRENT (fuzz_jpeg) | yes |
| 50 | 19 | 2,725 registered; 2,357 / 141 / 26 / 201; 94.41 / 94.36 / 93.38 % | mutants_run_a8b/mutants.out/*.txt | yes | CURRENT (mutation) | yes |
| 51 | 39 | nothings/stb #2012 and #2013 | none in evidence/ | no: external fact | not gated | untraced (external; see caveats) |
| 52 | 41 | default SSE2 build differs "on 56 of 404 JPEG files, all of them generated" | a8b_speed_r2/sse2_magnitude_gcc_20261020_122005.txt | yes: JPEG files tested 404 (generated 400, other 4); SSE2 differs 56 (generated 56, other 0) | CURRENT (simd) | yes (fixed in 43cbc8b8; was "56 of 404 generated JPEGs" at 0d8a35f5) |
| 53 | 43 | evidence fingerprint 11b0720822c32222 (25 files); freeze commit c1f6472639cd | tools/report.py evidence_fingerprint() over EVIDENCE_READS; FREEZE_COMMIT | yes: regeneration in the fresh clone reproduces it byte-identical | not gated (metadata) | yes |

## Result

- Numbers audited: 53 rows.
- Recomputed from raw evidence: 46 (row 52 now matches). Hand-typed literals whose values were verified against the named file: 5 (rows 12, 27, 29/49, 32/33, 48). External facts not checkable here: 2 (rows 30, 51).
- **Mismatches: 0.** Row 52 (MORNING.md:41) was a mismatch at 0d8a35f5 and is fixed by 43cbc8b8; the diff 0d8a35f5..43cbc8b8 touches only docs/morning_static.json and MORNING.md (that one sentence).

## Non-blocking caveats

- Literals in tools/readme_gen.py and tools/report.py (the "Disclosures" paragraph and the Limitations RSS line). Each value is verified above, but they are not computed: 10/30 (literal, value verified against tools/a8b_score.py); slow-unit 0.179 / 0.486 s (literal, value verified against fuzz_a8b_measurements.json; these are user CPU seconds, wall time is 0.224 / 0.526 s); RSS 2.66 / 1.33 / 1.74 / 0.87 GiB and 2.00x (literal, value verified against fuzz_a8b_measurements.json); "6 GB cap" (literal, value verified against fuzz_a8b_measurements.json method.cap).
- Issue numbers #2012/#2013 and the dates 2026-10-12 / 2026-10-15 have no `[fetched: URL]` tag and no evidence file (CLAUDE.md asks for a tag).
- MORNING table header "corpus+mutations vs C (core)": the freeze rows are generated cases only (no corpus or truncation run at the freeze).
- MORNING:39 "decide how to disclose the findings … (both reported as #2012 and #2013)" contradicts itself.
- README:21 labels the OOM replay "(A8b)"; its source is oom_replay_a13.txt (Phase B).
- MORNING:41 "Every number in the report is generated from raw logs": the report also copies hand-written FINDINGS.md / divergences.md text, and the literals above exist.
- report/index.html (not in scope of the per-number table): "no divergence log yet" although divergences.md exists; the function table is empty ("Mutants from 0 A3 shard outcomes"); "truncation prefixes, listed separately: 0".
- abi_inventory.txt (43 symbols) is pre-freeze and not in any gated section. The shim is unchanged since c1f6472, so the count still holds.
- Freshness is the report's rule, checkable only with .git. Without .git the report prints "not checkable without git". The tag-time guard is a8.sh tagcheck (frozen and measured paths against c1f6472, tools against 535638f, two pinned blobs). Both the report and tagcheck steps now fail when the regenerated README.md / MORNING.md / report/index.html differ from the committed files.
