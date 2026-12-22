# DECISIONS.md — the operator's inbox

Agents park every decision that is yours here, with a **recommended default**, and keep working. You clear it in a weekly 30-minute slot: accept the default, or override it. Rows marked **blocking** stop the dependent work until you rule; everything else proceeds on the default.

Dated records of decisions already taken: `docs/DECISIONS_2026-10-12.md` (the audit/red-team marks), `docs/DECISIONS_2026-10-15.md` (M0 rulings, the M2 findings, the mechanism disclosure).

## Open

| # | decision | recommended default | blocking? | what it gates |
|---|---|---|---|---|
| 1 | **Install the pre-push hook** (proposed in `tools/hooks/pre-push`, one line to install) | install it: it regenerates README/report and fails on any diff, then runs the anti-cheat self-test and the integrity check | no | keeps the docs and the evidence from drifting apart on every push | **Note:** its first run will fail on `M tools/verify_anticheat.sh` - the mode bit the agent committed so the anti-cheat step could run. That is the check asking for review, not a bug.
| 2 | **Approve amendment A8** (the v0.1 freeze) | approve as drafted; run 1 is already amended to your ruling | **yes** | every M1 freeze run | **Revised 2026-10-16:** OOM replay is now run 1, the frozen commit is recorded and the lock goes on before run 2, a crash also stops the freeze, and the PNG count cites its evidence. Still awaiting approval.
| 3 | **Launch mechanism for the long runs** (after the systemd rejection) | you launch run 7 (10-14 h) in a terminal; runs 2-6 are minutes to an hour and can be restarted if torn down | **yes** | A8 runs, chiefly run 7 | **Decided 2026-10-16:** the operator launches the long runs in `tmux`; exact commands in `docs/A8_RUNBOOK.md`.
| 4 | **Interop reference change**: `-O1` scalar -> the stated `-O2 -fwrapv -DSTBI_NO_SIMD` build | change it inside the A8 window (run 6) rather than now, so today's committed interop evidence stays a truthful record of what it measured | no | run 6, and the interop numbers the README quotes |
| 5 | **Which corpus files ship publicly** (`targets/stb_image/corpus`, libjpeg-turbo test images, 19 files incl. their LICENSE files) | ship all 19 with the licences already in that directory | no | M5 publication |
| 6 | **cJSON `print` family in v0.2?** | later, as the roadmap recommends; finish `json` first | no | M3 scope |
| 7 | **M3 TRACTOR corpus check**: approve the pre-registration drafted in `BENCHMARK.md` (amendment **A9**) before it runs | approve as drafted - it touches no Rust core and no existing evidence | no | the uninitialized-memory comparison TRACTOR invited |


## Recently closed (so the record is one place)

| decision | ruling | date |
|---|---|---|
| Freeze scope for v0.1 | PNG + JPEG only | 2026-10-16 |
| The 10 kill vectors for the 21 misses | listed as **open gaps**, not applied before the tag | 2026-10-16 |
| Long-run rule (`systemd-run --user`) | **rejected**; the ban stands, the runs that used it are kept with a notice | 2026-10-16 |
| Integrity-check base | operator sets `VERIMUN_BASE` to the pushed main | 2026-10-16 |
| Upstream facts (#2012/#2013 filed Oct 12) | confirmed; README and FINDINGS updated | 2026-10-16 |
| PNG 1M reference build (decision 8) | **approved 2026-10-16**: run 2 uses `SB_ORACLE=release_nosimd`; the sanitized default is a cross-check only | 2026-10-16 |
| PNG oracle widening (decision 9) | **decided 2026-10-17**: F-5 makes the plain build a non-deterministic reference; A10 widens the target to zero heap **and** stack and publishes the 273 plain-build divergences alongside | 2026-10-17 |
| Classifier gap for untranslated-loader successes (decision 11) | **applied then REVERTED 2026-10-17**: carrying the loader in the compared `family` byte regressed the harness (5,986 PNG and 31,794 JPEG divergences, about 106k cases moved out of jpeg). Reverted; the fix needs a separate loader channel (A12, proposed) | 2026-10-17 |
| Loader channel (A12) | **approved and APPLIED 2026-10-17**: a separate `loader_family` byte, decoded and never compared; per-family divergence-sample cap; the 1M gate allow lines committed in A12; 100k smoke matches the pre-A12 shape exactly and the `div_unknown_*` replays are 0. Request-level replay of the TGA file needs a `one` command (pending); the 1M gate covers it end to end | 2026-10-17 |
| JPEG divergence replay (decision 10) | **closed 2026-10-17**: identified by a standalone probe as TGA (untranslated), so no replay option was needed; the classifier fix carries the case | 2026-10-17 |
| verify-quick "stall" (2026-10-15) | **closed 2026-10-17**: the shim truncation sweep is real and slow - 2.6M compared, 0 divergences, 5,571 C crashes (all ub_crash_rust_equals_plain_scalar_build), 3,636 s wall vs ~200 s CPU; respawn cost investigated after the freeze, no harness changes now | 2026-10-17 |

## Standing shape of an entry

One row per decision: what it is, the recommended default, whether it blocks, and what it gates. Keep it short enough to clear in half an hour.
