# REPORTS — the report log (chat gets commit ids and PASS/STOP only, per the 2026-10-17 workflow change)
# 
# Before 2026-10-21, commits by both the operator and the agent appear as overnight-run. From 02515a9, agent commits are OpenRusty (agent) and operator commits are Lancer. Operator approvals before that date are identified by this record, not by author.

Each entry: what ran, what it showed, what is open. Newest at the bottom.

## 2026-10-17 — A12 applied (loader channel), A11 reverted, and the A8 driver

**What changed**

* **A11 reverted.** A11 carried the loader identity in the `family` byte. That byte is both a compared field and the per-family attribution key, so the change manufactured divergences on query ops (`family c=9 rust=0/5`) and moved about 106k cases out of the jpeg family. The three post-A11 1M result files are committed unchanged as evidence (`png_gen1m_a10.jsonl`, `png_gen1m_asan_a10.jsonl`, `jpeg_gen1m_a10.jsonl`).
* **A12 applied** (approved 2026-10-17). A separate `loader_family` byte is produced by the worker from the same reader the request uses, decoded into `Outcome.loader_family`, never compared, and used only to count a load as a skip when it **succeeded** through an untranslated loader (`loader_family <= 8`). `family` is untouched.
* **Per-family divergence samples** (40 per family) in `verimun-diff/src/run.rs`, so one family cannot consume the 200-sample budget.
* **`tools/a8.sh`** — the A8 driver: subcommands `oom`, `lock`, `run2`, `run3`, `crosscheck`, `run6`, `check`; preconditions (clean tree, lock state, previous step), gate via `check_family_counts.py`, full log under `evidence/stb_image/a8_logs/`, exactly one final line `PASS` or `STOP: <reason>`.

**Verification**

* `div_unknown_*` repro files replay at **0 divergences**.
* Callback-mode loader probe on the run-3 file: **family 8 (TGA)**.
* Unit tests: `a12_tests` (success + untranslated → counted skip; failure or no loader → not skipped) — 2/2; `harness_checks` 5/5.
* **100k PNG smoke** against the pre-A12 baseline: exact match. The smoke first exposed a **1,484-case over-skip** (failed loads and "no loader" treated as untranslated-loader successes); the rule was narrowed until it passed.

**Open**

* A request-level replay of the TGA file needs a `one` command in `sbdiff` (the case is generator-only); the 1M gate exercises it end to end.
* Freeze runs are **not** executed: the operator does them on 2026-10-18 with `tools/a8.sh`.

## 2026-10-18 - review fixes on f27adac (a8.sh + worker); two smokes pass

* **run2 / check gate:** `--allow png:divergences=-273` added, because the baseline (`png_gen1m.jsonl`) is the **pre-A10 plain build** and A10's zero heap-and-stack removes exactly those 273 F-5 divergences. Declared in A12's gate text before any run.
* **`need_clean`:** now `git status --porcelain --untracked-files=no`, so `a8_logs/` and the run outputs cannot STOP the `lock` step.
* **worker `family_of_reader`:** `rewind(f)` before returning in file mode. The probe left the FILE mid-stream, so a file-mode load started at the wrong offset - exactly the latent defect the review named (shim-subject runs).
* **`a8.sh`:** no step removes an output any more; each STOPs if its evidence file already exists. The OOM step logs `criterion 4: not reproduced outside the fuzzer` when divergences are 0, and the `c_null true / rust false` branch is labelled correctly: the C failed to allocate and Rust decoded, so the criterion is not violated.
* **Verification:** the 100k PNG smoke after the rewind fix matches the pre-A12 baseline exactly; a **shim-subject corpus smoke including file mode** reports **0 divergences** on every line (912, 279, 36,660 cases among them). Workers and the shim worker rebuilt.

## 2026-10-18 - run 3 STOP after the gate: one undeclared move

* run 3 stopped because `jpeg compared -1` was not declared. That is the arithmetic consequence of the declared TGA move (divergences -1, unsupported +1, compared -1): a skipped case leaves every count, not just the divergence bucket. Everything else matched, and the run ended at 0 divergences.
* Fixed in docs and tools only, lock untouched: A12 now declares `--allow jpeg:compared=-1` and records that it was added after the run-3 STOP, that it is the arithmetic consequence of the declared move, and that `jpeg_gen1m_a12.jsonl` plus its log are kept unchanged. `a8.sh` run3 writes `jpeg_gen1m_a12b.jsonl` (a12 stays as the STOP evidence), and both run3 and check carry the third allow.
* No runs executed.

## 2026-10-19 - A8 full-core mutation: 2,500 caught, 0 missed, 24 hangs

* Script: `tools/a8_score.py` reads the four verdict files and prints every number. 2,725 mutants = 2,500 caught + 0 missed + 24 timeouts + 201 unviable; testable 2,524; **0 ICE** in the unviable set.
* Treatments: hangs caught 100.00 % (2,524/2,524), hangs excluded 100.00 % (2,500/2,500), hangs missed **99.05 %** (2,500/2,524). No equivalents are claimed, so the equivalents-out variant equals the raw set. Hardened run; blind reference 91.93 % (read from `MUTATION_A6d.md`, not recomputed). A6 equivalent wrong-call rate quoted: 10 of 30 = 33.33 %.
* Triage: `missed.txt` empty; all **24 timeouts are hangs, all class K**, 0 E, 0 unconfirmed. **0 carry-overs** from A6f; and the 41 A6f survivors are all caught here. Structural cause: the per-case limit arms only for JPEG, so these 24 are bounded only by the 730 s per-mutant budget; one watchdog-for-all-ops change turns them into bounded failures (proposed in `proposals/A8_VECTORS.md`, not applied).
* Written up in `evidence/stb_image/MUTATION_A8.md`; lock stayed on; nothing applied.

## 2026-10-19 - A/B: fixed tree vs 59aefae (A10 in, A11 reverted, A12 absent)

**Suites:** 59aefae **14/14 pass in 26.74 s** (RC=0); current tree 14/14 in 17.49 s. So the ~250 s figure was never the clean-tree suite - the baseline is 26.74 s, and both trees are fast.

**Per-command table** (same options both sides; `sbdiff` from each tree; sequential, so timings are comparable):

```
test         compared old        new      d  unsup old    new |  secs old     new       d
corpus              23874      56520 +32646       1326   1326 |    2.30    9.30   +7.00
trunc              890370     933415 +43045      40605  41805 |    4.60    8.20   +3.60
zlib                 3000       3000     +0          0      0 |    0.00    0.00   +0.00
gen                 29825      29825     +0        175    175 |    0.80    0.80   +0.00
helpers            148640     148640     +0          0      0 |    1.70    1.70   +0.00
ctx                 10000      10000     +0          0      0 |    0.10    0.10   +0.00
convert               312        312     +0          0      0 |    0.00    0.00   +0.00
hdr                  8014       8014     +0          0      0 |    0.20    0.20   +0.00
dims                  420        420     +0          0      0 |    6.40    6.40   +0.00
zlib2               10000      10000     +0          0      0 |    0.10    0.10   +0.00
headers             15000      15000     +0          0      0 |    0.20    0.20   +0.00
header_fixed          556        556     +0          0      0 |    0.00    0.00   +0.00
jpegprefix          83257      98212 +14955         18    408 |   21.80    2.60  -19.20
genjpeg              4432       4391    -41         26     25 |    0.60    0.80   +0.20
```

**Count drops: genjpeg, compared -41.** Cause visible in the family breakdown: the old tree generates **336** jpeg corpus cases, the new tree **32,982**, and the old tree has no `?` (C-crash) family at all while the new one has **954 crashing corpus cases** and **84 crashing genjpeg cases** (old: 42). Same corpus files (1.3 MB, identical sizes, 20 files), same flags, same seed.

**Conclusion: the A/B is inconclusive, not a pass.** Ten of fourteen commands match exactly (zlib, gen, helpers, ctx, convert, hdr, dims, zlib2, headers, header_fixed), which is the block that covers the internal-op framing fix. The four corpus-driven commands (corpus, trunc, jpegprefix, genjpeg) differ in **how many cases are generated**, which A12 cannot explain - it touches neither the corpus nor the generators. Something about the 59aefae worktree build differs from the current tree's build beyond the source diff; until that is identified the timing comparison and the genjpeg delta are not attributable.

**No source change pushed.** The fix, the framing test, the a8.sh gate changes and the MUTATION_A8 banner remain uncommitted in the working tree.

## 2026-10-19 - A/B explained: the 59aefae worktree lacks the 400 generated JPEGs (M2)

**Confirmed.** The four corpus-driven A/B deltas are a corpus-population difference, not a source difference.

* `targets/stb_image/corpus/` is identical in both trees: 20 tracked files (4 jpg, 3 png, 3 bmp, 2 txt, 2 icc, and 1 each of sha256, scan, ppm, pgm, md, ijg); the four JPEG SHA-256s match. `tools/check_corpus.sh stb_image` in the 59aefae worktree prints `check_corpus: ok (19 files, sha256 verified)`, exit 0.
* `build/stb_image/gen_corpus/jpeg/` has **400 `gen_*.jpg`** in `<repo root>` and **0 files (the directory is absent)** in `~/.cache/verimun-ab-59aefae`. The path is untracked because `.gitignore:2` ignores `/build`; `git ls-files build` is 0.
* Cause: `tools/fuzz.sh` writes the 400 files with `sbdiff writejpegs --seed 77 --cases 400` into `build/stb_image/gen_corpus/jpeg`. A git worktree checks out only tracked files, so 59aefae sees **4 JPEGs** and the current tree sees **404**. The differential corpus loader also reads `build/stb_image/gen_corpus` (`targets/stb_image/harness/src/corpus.rs:24`), which is why the worktree generated **336** jpeg corpus cases against the current tree's **32,982**, with no `?`/C-crash family. Same explanation for `trunc`, `jpegprefix` and `genjpeg`.
* **The corpus check is blind to this.** `tools/check_corpus.sh` verifies only `targets/stb_image/corpus/MANIFEST.sha256`; `build/stb_image/gen_corpus` has no manifest and is not in scope. A passing check does not mean the run corpus is complete.
* A clean clone gets the **300 tracked image files** (285 png, 4 jpg, 3 bmp, 4 ppm, 4 pgm) and **0 of the 400 generated JPEGs** until `tools/fuzz.sh` runs. With the generated set missing, `interop.sh` silently runs 300 files and still prints PASS (already REVIEW.md finding 9).

**A/B verdict for the fix:** the 10 non-corpus commands are identical, including the four internal-op tests the fix restores; the four corpus-driven commands differ only in generated case counts, explained above. The fix passes and is pushed to `review`.

**M2, not fixed now:** make the generated corpus reproducible from a clean clone (generate it in `make verify-quick`/`REPRODUCE.md`, or add a manifest/check that fails when it is absent). Deferred until after the freeze.


## 2026-10-20 - A8b run 6b: valid; the post-run zero-comparison STOP was a gate false positive

Run 6b produced 2,725 mutants: 2,357 caught, 141 missed, 26 timeout, 201 unviable. The post-run zero-comparison gate STOPped falsely.

- 2,324 logs contain a line of the form testname: only N comparisons.
- 0 contain it without another real failure.
- verimun-diff is fail-fast: the first real failure sets a static FAILED, and concurrent tests then abort with only N comparisons. The line is a consequence, not the failure.
- The old gate searched the whole pre-check scratch tree and matched only the literal only 0. a8.sh now greps only the captured diff_smoke output, requires 14 passed; 0 failed, and stops only when a campaign log has only N comparisons and no other failure.
- Post-run gates that the early STOP skipped: ICE 0; A6f overlap 0 caught, 41/41 still missed. Median per-mutant test time for the missed set: 270 s. Lock stayed ON.

Triage: 167 survivors (141 missed + 26 timeouts) = 117 real gap (K+G), 6 equivalent (E), 23 untestable at harness scale (C), 21 unconfirmed (U). The 41 A6f carry-overs reuse their earlier calls (20 U, 10 K, 1 E, 2 G, 8 C); the 10 prior equivalent calls that were disproven are caught in 6b. C is not equivalence: the 23 C rows change only a reservation/probe size or growth schedule; the G rows are the multi-GB return-path cases. Raw scores: 94.41 % (hangs caught), 94.36 % (hangs excluded), 93.38 % (hangs missed); equivalents-out (E only) 94.64 / 94.58 / 93.61, never subtracting U. The 10/30 = 33.33 % prior wrong-call rate applies to the 6 E calls, none of which was tested under the lock. Details: evidence/stb_image/MUTATION_A8B.md; proposed vectors: evidence/stb_image/proposals/A8B_VECTORS.md. Nothing applied.

## 2026-10-20 - pre-Phase-B report/tagcheck evidence superseded

* a8b_report.txt, tagcheck.9e4cd11dc74f.pass and a8b_tagcheck.txt were produced at 20:25, before the Phase-B 1M-per-family runs.
* They remain in place as evidence and are not the final check.
* report/tagcheck write a13_report.txt/a13_tagcheck.txt and use their own keyed markers.
  report requires speedb; tagcheck requires report plus every Phase-B marker and the full earlier chain.

## 2026-10-21 - report.py/readme_gen.py load one file per number; number tracer

* Every number report.py and readme_gen.py print is loaded from the file that provenance names: PNG/JPEG counts from
  png_gen1m_a13b.jsonl / jpeg_gen1m_a13b.jsonl, performance from a8b_speed_r4/bench.after.json and a8b_speed_r4/jpeg.json,
  lint and anti-cheat from a8b_lint.txt, mutation from MUTATION_A8B.md + a8b_triage.json, OOM from oom_replay_a13.txt.
  No code path reads diff_run.jsonl, the a4 runs, clippy.json, anticheat.txt or a8b_speed_r3 any more.
* The pre-JPEG diff run is not read; its rows are gone from every section heading, so a label can no longer name one file
  while the table counts another.
* tools/trace_numbers.py defines the same rule independently: a numeric token in README.md or MORNING.md must appear in a
  freeze-era evidence file, in the output of a named script (a8b_score.py, upstream_summary.py, report.py), or in an
  explicit metadata map. Run: `python3 tools/trace_numbers.py README.md MORNING.md` -> PASS (144 numbers traced).
* New step `trace`: requires report and runs before `tagcheck` in the chain (output naming and marker keying
  are superseded by the 2026-10-21 entry below).

## 2026-10-21 - derived outputs are re-runnable and keyed by HEAD; tracer restricted to freeze evidence

* report/trace/tagcheck no longer write fixed names or key their markers by the frozen-path hash. Each
  writes evidence/stb_image/report_<sha>.txt, trace_<sha>.txt, tagcheck_<sha>.txt for the short HEAD sha and
  keys its marker the same way (a8_logs/<step>.<sha>.pass). Re-running at the same HEAD regenerates the file;
  a new commit cannot inherit the old PASS.
* tagcheck requires the report and trace markers for the current HEAD, then every measurement marker
  (corpus, oom, lock, run2, run3, crosscheck, run6check, run2b, run3b, oomreplayb, speedb, speed, interop,
  upstream, threaded, fuzzcheck, lint) and the frozen-path diff.
* This supersedes the fixed-name a13_report.txt, a13_tagcheck.txt and a13_trace.txt from 10c96bd; those files
  stay in place as evidence and are not the final check.
* MORNING.md is generated from the same loader as README.md: the disclosures (C assertions excluded, JPEG
  cb_prefix cases) come from report.disclosure_stats(), which reads jpeg_gen1m_a13b.jsonl, so both documents
  print 13 and 31. MORNING's JPEG row now prints the measured jpeg.json median (1.38x vs C NO_SIMD, 1.52x vs
  SSE2, n=361) instead of "not run", and the two fuzz OOMs link to FUZZ_A8B.md, not JPEG_STATUS.md.
* Pre-freeze figures are out of the generated disclosures: the A10 plain-build numbers (273/991,566) and the
  A6 baseline percentages (96.96/91.93) are no longer printed; the text points at divergences.md and
  MUTATION_A8B.md instead. The A6 history's 30 equivalence calls / 10 disproven stays because MUTATION_A8B.md
  states it.
* tools/trace_numbers.py now accepts only freeze-era evidence (a13b runs, a8b lint/interop/threaded/speed/fuzz,
  FUZZ_A8B.md, MUTATION_A8B.md, a8b_triage.json, fuzz_a8b_measurements.json, the run2b/run3b logs) plus the
  output of named scripts. Pre-freeze evidence (diff_run, A4, A6/A10 files, clippy.json, anticheat.txt,
  a8b_speed_r3) cannot satisfy a match, and neither can prose files (BENCHMARK.md, FINDINGS.md, docs/REPORTS.md).
  Its header states that PASS means "found in freeze evidence", not "correct": a token can match a coincidental
  occurrence, and placement or sentence meaning is not checked.
* README's differential lines no longer quote the requested 1,020,000 cases, which no freeze-era file records;
  they print the recorded case counts (1,011,414 PNG, 1,010,177 JPEG).

## 2026-10-21 - generated docs are deterministic; steps renamed

* report.py/readme_gen.py now cite the freeze commit (evidence/stb_image/FREEZE_COMMIT, committed) and an
  evidence fingerprint: sha256 over the 21 evidence files the generators read, printed as 16 hex characters.
  Neither HEAD nor a generation time appears in README.md, MORNING.md or report/index.html, so a new commit
  that changes only docs or prose no longer changes the generated pages.
* Proven: two consecutive runs at one commit produce byte-identical README.md, MORNING.md and
  report/index.html (sha256sum -c over the first run's list: three OK).
* Steps renamed: report13 -> report, tagcheck13 -> tagcheck. The pre-Phase-B steps are now report_prephaseb
  and tagcheck_prephaseb and are kept only as history: their fixed-name outputs a8b_report.txt and
  a8b_tagcheck.txt and their keyed markers stay in place as evidence but are not part of the chain.
* report writes evidence/stb_image/report_<sha>.txt; trace writes trace_<sha>.txt and requires report;
  tagcheck writes tagcheck_<sha>.txt and requires report and trace markers for the current HEAD plus every
  measurement marker and the frozen-path diff.
* report_prephaseb/tagcheck_prephaseb still reference the pre-Phase-B fixed-name outputs and are not expected
  to pass; they exist so the history of what ran is readable.

## 2026-10-21 - pre-tag review fixes (generators and docs only)

* MORNING anti-cheat reads the clean-tree result from a8b_lint.txt: clean tree exit 0, planted violation exit 1 and
  reported. The FAIL line belongs to the planted copy the self-test injects; it is not a finding about the tree.
* Shim differential is "not run at freeze" in MORNING, the scorecard and README. The unexplained-divergence
  criterion is core-only; the shim is covered by interop, threaded and upstream tests, not by a shim-vs-C run.
* Criteria read measured evidence instead of hard-coded None: JPEG performance from a8b_speed_r4/jpeg.json
  (core/noSIMD 1.38x, gated at 1.5x) and shim unsafe items from unsafe_map.json (73 items, 410 lines, 0 missing
  SAFETY). Header counts: 17 pass, 0 fail, 3 not run.
* evidence_lib.run_stamp finds <file name>.stamp.txt (jpeg_gen1m_a13b.jsonl.stamp.txt) in key: value form, so the
  JPEG detail reads oracle release_nosimd from the run stamp instead of guessing from counters.
* The fake 0/0 SIMD table is gone. README and MORNING publish the SSE2-vs-scalar measurement from
  a8b_speed_r2/sse2_magnitude_gcc_20261020_122005.txt: 56 of 404 JPEG files differ, max per-channel 255,
  0 shape/status differences, 13 scalar UB aborts (11 also differ). The differential compares Rust with the
  scalar build, so these are differences between two C builds.
* trace_numbers.py is read-only: report.py and upstream_summary.py gained a --check mode, and the tracer never
  writes into evidence/. Upstream case paths resolve relative to the repo root in upstream_summary.py.
* README restores the A10 plain-build count next to the corrected figures (273 divergences in 991,566 compared,
  recorded as history, not counted as freeze evidence).
* Cheap extras: "sanitized C" -> release_nosimd; "prove" -> "test"; finished fuzz/mutation campaign removed from
  What's next; disclosed that cargo-mutants ran the core package only (diff_smoke pre-check covered the rest);
  README labels the two JPEG fuzz OOMs as libFuzzer harness memory-budget artifacts, not decoder crashes.
* Determinism: the generators depend only on evidence (freeze commit + evidence fingerprint). (Superseded on
  2026-10-21: the provenance snapshot described here is no longer read; see the next entry.)

## 2026-10-21 - honest provenance, git-free generation, gate change

* evidence_lib._family maps a recorded absolute case path to the repo-relative tail from targets/ onward, so a
  summary produced in another checkout resolves to the same file here.
* Provenance is evidence-only: a run stamp (commit) or stamp.txt (freeze tree). No git log, no HEAD, no snapshot.
  A file without its own run stamp is UNKNOWN; nothing is promoted to CURRENT. evidence/stb_image/provenance.json
  is left in place as evidence but is no longer read.
* report.py sections() no longer forces f["status"] = "CURRENT": each section carries its computed status
  (CURRENT / STALE / UNKNOWN / HAND-WRITTEN / NOT RUN AT FREEZE). Without .git, sections with no run stamp are UNKNOWN.
* SIMD scope is "sse2" (targets/stb_image/upstream + targets/stb_image/oracle): sse2_magnitude.sh compiles the
  upstream C itself and does not use build_worker.sh.
* A8 gate: PASS only when no section is STALE; every UNKNOWN section is listed by name in the same line.
  Current output: "A8 gate: PASS (0 STALE, 15 UNKNOWN disclosed: ...; 3 hand-written, 1 not run)".
* README mutation sentence is the exact agreed wording (core package only, mutants tested against core and
  harness, unmutated harness checked once by diff_smoke). The shim unsafe count is labelled "pre-freeze (shim
  unchanged since d495fab)". The OOM row cites FUZZ_A8B.md's combined-process RSS cap instead of F-6, which is
  the shim peak-RSS finding.
* Proof: git archive HEAD -> /tmp/arch, regenerate there, diff README.md, MORNING.md and report/index.html
  against the committed files: empty (see the run log for the pasted diff).

## 2026-10-21 - real section status, A8 gate as written

* A section is CURRENT only when (a) the producing step's a8_logs pass marker exists at key
  9e4cd11dc74f, (b) the frozen-path key recomputed from the checkout equals 9e4cd11dc74f, and (c) the
  section's other measured paths (shim, fuzz, bench, upstream, build_worker.sh, tools/sse2_magnitude.sh)
  are unchanged since the freeze commit c1f6472. Anything else is STALE. Lockfiles are excluded from (c).
* build_worker.sh is the one exception: it changed after the freeze for parallelism only. It counts as
  unchanged when the release_nosimd worker sha256 still equals a69e4866..., and the provenance row says so.
* Without .git every computed section renders "not checkable without git"; the gate prints that instead of PASS.
* A8 as written: the gate is FAIL unless every computed section is CURRENT. Demonstrated on a scratch clone
  with a one-line comment added to core/src/convert.rs: "A8 gate: FAIL (not CURRENT: diff_png, ... simd)".
  On this checkout (with .git, the a8_logs markers and the pinned blobs) the tree prints "A8 gate: PASS (all 15 computed sections CURRENT; 3 hand-written, 1 not run)"; a machine without .git reports "not checkable without git", so this holds for this checkout, not for every machine.
* tagcheck's frozen-path diff now also covers targets/stb_image/shim, fuzz, bench, upstream,
  build_worker.sh and tools/sse2_magnitude.sh, with the same worker-sha exception.
* Provenance wording: the freeze commit is c1f6472; d495fab is only the tree stamp.txt recorded and is
  labelled as such. Files with .stamp.txt sidecars no longer claim to have no run stamp.
* provenance.json is no longer hashed into the fingerprint and --write-provenance is removed; the file is
  left untouched as evidence.
* README's mutation row carries the numbers again (2,725 registered; 2,357 caught, 141 missed, 26 hangs,
  201 unviable; 94.41 / 94.36 / 93.38) followed by the agreed sentence about the core-only baseline.
* Proof of archive regeneration at this commit: README.md and MORNING.md diffs empty; report/index.html
  differs only in status badges ("CURRENT" in the checkout, "not checkable without git" in the archive).

## 2026-10-21 - evidence bound to its marker; unsafe step; proofs

* Each section now names the evidence files it reads. CURRENT requires: the step's marker at 9e4cd11dc74f exists;
  every listed file is unchanged since the commit that added that marker; the frozen key recomputes to
  9e4cd11dc74f; and the extra measured paths are unchanged since c1f6472 (bench/speed tools since 535638f).
  A derived file counts only when upstream_summary.py --check regenerates it byte-identical from the raw tsv.
  MUTATION_A8B.md is shown as HAND-WRITTEN, not evidence.
* Exactly two exceptions, pinned by blob id: build_worker.sh passes only when its HEAD blob equals the blob at
  eb2d6e90 (parallelism only; the worker sha256 a69e4866 stays on the row as information), and
  targets/stb_image/fuzz/Cargo.lock only when its HEAD blob equals the blob at f878ddb1. The worker-binary hash
  check is deleted. Root Cargo.lock is checked; no blanket lockfile exclusion remains.
* New a8 step "unsafe" scans the shim with tools/unsafe_map.py into evidence/stb_image/unsafe_map_a8b.json
  (73 items / 410 lines / 0 missing SAFETY) and writes its own marker; the unsafe section no longer rides on lint.
* tagcheck widens to targets/stb_image/core (not core/src), root Cargo.lock, the same two blob exceptions, and
  tools/jpeg_bench*, tools/bench.sh against 535638f.
* Wording: fuzz and mutation rows say "verified by fuzzcheck / run6check (A13.2 / A13.1); producing step STOPped".
  The report header defines CURRENT instead of mentioning an unknown revision.
* Proofs on this machine and this commit (not a claim about every machine):
  - interop.txt swapped for an older copy in a scratch clone: A8 gate FAIL (not CURRENT: interop).
  - junk appended to targets/stb_image/fuzz/Cargo.lock: A8 gate FAIL (fuzz_png, fuzz_jpeg, anticheat, clippy).
  - flag change in build_worker.sh: A8 gate FAIL (diff_png, diff_jpeg, oom).
  - real tree: A8 gate PASS, 15 computed sections CURRENT.
  - fresh clone gate: NOT run here. This PC has a fixed checkout path, so a clone still resolves
    that path; the check is left to Claude on a machine without it.
  - git archive: README.md and MORNING.md byte-identical; report/index.html differs only in status lines
    (CURRENT in a checkout, "not checkable without git" in an archive). Numbers are identical.
* Machine qualification: the PASS statements above describe this checkout, which has .git, the a8_logs markers
  and the pinned blobs. A machine without .git renders every computed section "not checkable without git" and the
  gate prints that instead of PASS; the archive equality claim is about numbers and status lines only. A
  fresh-clone gate is unrun here for the same fixed-path reason and is left to Claude.

## 2026-10-21 - review of cd59528: marker history, raw counts, unsafe and worker scope

* `marker_commit` is the FIRST commit that added `a8_logs/<step>.<key>.pass`; any later delete or modify of
  that marker makes the section STALE (`git log --diff-filter=DM` non-empty).
* `tools/upstream_summary.py` and `evidence_lib` share one `family()` classifier: both map a recorded
  absolute path to its `targets/` tail before reading the header.
* Unsafe numbers and the provenance row come from `unsafe_map_a8b.json`, the file the gate checks; "pre-freeze"
  and UNKNOWN are gone from the report and MORNING. One line states that SAFETY is checked on blocks and impls
  only, per criterion 1b.
* Mutation counts and scores are computed at generation time by `a8b_score.compute()` from
  `mutants_run_a8b/mutants.out/*.txt` (2,725 / 2,357 / 141 / 26 / 201; 94.41 / 94.36 / 93.38); those files are
  in the section's checked list. `MUTATION_A8B.md` is no longer parsed.
* `FUZZ_A8B.md` and `fuzz_a8b_measurements.json` are in fuzz_jpeg's checked files. The build_worker.sh note is
  printed only on sections that list the worker. The report header defines CURRENT instead of "revision unknown".
* Proofs, scratch clones with the current tools: speedb marker deleted then re-added -> `A8 gate: FAIL (not
  CURRENT: bench, jpeg_speed)`; one caught.txt line edited -> `A8 gate: FAIL (not CURRENT: mutation)`; real tree
  -> `A8 gate: PASS (all 15 computed sections CURRENT)`.
* The fresh-clone gate was not run here: this PC has a fixed checkout path on every run. Claude runs it.
- 2026-10-22: The evidence-auditor record for 43cbc8b (0 mismatches, evidence/stb_image/AUDIT_2026-10-22_pretag_43cbc8b.md) was committed after the v0.1-evidence tag (724aff5) because a copy step failed. The tag contains 43cbc8b unchanged, so the audit applies to it.
