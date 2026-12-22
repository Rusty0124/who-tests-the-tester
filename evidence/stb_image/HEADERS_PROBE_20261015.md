# Headers command probe (2026-10-15): resolving the "0.18 s" flag

Question raised while reviewing H1/A6f: `all_family_headers_match_c` passes in ~0.18 s while asserting `compared >= 14_000` (`diff_smoke.rs`), which looked impossible for 15,000 requests against a subprocess oracle.

Method: ran the command directly (no test harness):

```
./target/fastcheck/sbdiff headers --cases 30000 --threads 4 --label headers-probe --json /tmp/hdr.json
```

Raw per-family result lines (each family reports its own case/compare counts; `secs` 0.2 for all):

| family slot | compared |
|---|---|
| 1 | 1,220 |
| 2 | 891 |
| 3 | 2,158 |
| 4 | 1,160 |
| 5 | 735 |
| 6 | 346 |
| 7 | 1,058 |
| 8 | 296 |
| 9 | 7,136 |
| **total** | **15,000** |

`divergences: 0` in every line, `unsupported: 0`, wall time ~0.2 s. 15,000 = `cases / 2` as the triage stated, each thread emitting `cases / 2 / threads` requests.

**Verdict: the flag is resolved and the test is fine.** 15,000 header requests is real, the `compared >= 14_000` assertion holds with 1,000 to spare, and ~13 us per request across 4 threads is plausible for a tiny request/response over the oracle worker's pipe. The 0.18 s is cheap because header requests are tiny parses - unlike `corpus`/`genjpeg`, which decode whole images and take minutes. No silent skipping, no missing cases.

Related fix in the same session: `tools/mutants_summary.py` no longer defaults silently to `evidence/<t>/mutants_run` (the A6e trap where a 3-mutant re-run printed the old 274-mutant score). It now uses the most recently modified `mutants_run*` directory when no run dir is given, echoes which directory it read, records it as `source_run_dir`, and fails loudly when an explicitly named run dir has no `outcomes.json`.
