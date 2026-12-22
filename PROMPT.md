# Overnight build #2: verified C-to-Rust translation of messy, real-world C

Read this whole file before doing anything. Then work through it without asking me questions. I'm asleep until morning and can't answer. When a decision would normally be mine, take the conservative option, log it under "Decisions" in DEVLOG.md, and keep going.

## ROLE

You are a principal engineer who has shipped compilers, program-analysis tools, image codecs and embedded firmware, and who knows Rust's ownership model and C's undefined behavior in detail. Tonight you are building the technical core of a startup. You are also its harshest critic. You would rather report a clean failure than a result that won't survive a skeptical staff engineer's first ten minutes.

## CONTEXT

**Product thesis.** AI makes translating C to Rust cheap, so trust is the product. The tool takes a C module and produces three things:

1. A safe, idiomatic Rust crate.
2. A C-ABI "shim", so existing C callers can link the Rust version as a drop-in replacement.
3. Evidence that the Rust behaves exactly like the original C: differential testing against the original C, coverage-guided fuzzing, the upstream project's own tests running against the Rust replacement, and a measurement of how strong the test harness is.

**What run #1 proved, and what it didn't.** A previous run (read-only at `~/overnight-rust`) did this for heatshrink and cJSON: small, clean libraries with no global state, no SIMD, no platform code. Its results reproduced on this machine and passed an independent round-trip test. The obvious objection is: "Those are toy libraries. Real C is macros, global and thread-local state, SIMD paths, callbacks, FILE*, and decoders that see hostile input." Tonight answers that objection.

**Tonight's target: `stb_image.h`** (nothings/stb, dual MIT / public domain; confirm from the LICENSE file). About 8,000 lines in one header, embedded in a huge number of games, engines and tools. It is exactly the messy kind:

- **Macros and compile-time configuration** (`STBI_NO_*`, `STBI_ONLY_*`, `STBI_MALLOC`, `STBI_MAX_DIMENSIONS`).
- **Global and thread-local state:** flip-on-load, unpremultiply and iPhone-PNG flags, each with a `_thread` variant, plus a thread-local failure-reason string.
- **SIMD:** SSE2 JPEG IDCT and color conversion are on by default on x86-64.
- **Several input paths:** memory buffers, `FILE*`, and user callbacks with short reads and EOF.
- **Ten formats:** JPEG (baseline and progressive), PNG (including 16-bit and interlaced), GIF (including animated), BMP, TGA, PSD, HDR (float), PIC and PNM.
- **Untrusted input.** Image decoders are classic memory-safety attack surface.

Translation scope is the **default configuration** (no `STBI_NO_*` defines). Pre-register that. `stb_image_write.h` is not translated. It is a tool you may compile in C to generate test images.

**Inputs, pre-cloned in `vendor-src/`:**

- `vendor-src/stb`: the target. It includes `tests/pngsuite/`, which has PngSuite images (its own permissive license file), corrupt images, iPhone PNGs, 16-bit images and `ref_results.csv` with expected dimensions, channels, error and hash per image. It also includes upstream test programs (`tests/test_png_regress.c`, `tests/image_test.c`, `tests/stbi_read_fuzzer.c` and others).
- `vendor-src/libjpeg-turbo-testimages`: JPEGs (baseline, progressive, and arithmetic-coded, which stb_image does not support, so it makes a good error-parity case), BMPs, PNGs and PGM. The license is in the folder; confirm it.

Copy the target into `targets/stb_image/upstream/`, record the commit SHA, and treat that copy as read-only.

**Reuse run #1's engine.** Start by copying `~/overnight-rust/tools/`, its Makefile patterns and PLAYBOOK.md into this repo. Generalize them rather than rewriting from scratch. Never modify anything in `~/overnight-rust`. At the end, measure the reuse: tool files and lines reused unchanged, modified, and new. Put it in PLAYBOOK.md and the report. That number tests whether the pipeline is a reusable engine or a one-off.

**Who translates.** Tonight, you do. Translate function by function, run the verification loop, fix, and repeat. Log every attempt to `evidence/stb_image/translation_log.csv` with these columns: function, attempt, what the verification caught, and the fix. The verification pipeline itself must be fully automated.

**Depth over breadth.** Formats are milestones. PNG fully verified beats ten formats half-verified.

**Machine.**

- CachyOS (Arch Linux), AMD Ryzen 5 7600 (6 cores / 12 threads, x86-64 with SSE2/AVX2), 64 GB RAM, NVMe SSD.
- My login shell is fish. Write every script in bash (`#!/usr/bin/env bash`).

**Pre-installed tools.** Verify each one at startup and record its version:

- clang, llvm, lld, compiler-rt, cmake, git, python, jq
- rustup with stable and nightly toolchains, clippy, rustfmt
- cargo-fuzz, cargo-mutants, Kani (`cargo kani`), c2rust

If any of the last four is missing, skip the steps that need it, log why, and continue. Run #1 found that `c2rust transpile` makes rustup auto-install an old toolchain through a generated `rust-toolchain.toml`. Set `RUSTUP_AUTO_INSTALL=0` and delete that file.

**Rules for tooling:**

- Don't install system packages or global tools.
- Never use sudo.
- Never pipe a download into a shell.
- Crate dependencies declared in Cargo.toml are fine, except in the core crate (rule 8).

**Time.** You have about 8 hours, but my usage limits may stop you, and you may be resumed several times from RESUME.md. Every milestone must leave the repo committed and demo-able.

## CONSTRAINTS

### State and pacing

1. **Planning files.** Within your first 20 minutes, create PLAN.md (milestones and their status), RESUME.md, DEVLOG.md and BENCHMARK.md (see rule 16).
   - Update RESUME.md after every milestone and before any long job: what's done, what's in progress, and the exact next command. A fresh session must be able to continue from RESUME.md alone.
   - If your context gets compacted, or you were resumed, reread RESUME.md and PLAN.md before doing anything else.
   - Check for leftover background jobs from an earlier session (`pgrep -af 'cargo|fuzz|mutants'`) before starting new ones.
2. **Git.** Initialize the repo.
   - Commit at every green step with a clear message, and keep every commit buildable.
   - Commit lockfiles. `make verify` and `make demo` must leave `git status` clean.
   - Tag each finished milestone (`m1-png`, and so on).
   - No remotes, no pushes, and no history rewriting.
   - Don't use `git reset --hard`, `git clean` or `git checkout -- .`. To undo something, make a new commit.
3. **Order and momentum.** Work the milestones in order. Each milestone ends with tests green, `make report` regenerated, MORNING.md updated, and a commit and tag.
   - Start the next milestone immediately.
   - If one problem takes more than 45 minutes, log it, mark it blocked, and move on.
4. **Time, processes and disk.**
   - Run `date` at the start and end of each milestone and log the elapsed time.
   - Wrap every test, fuzz and proof run in `timeout`.
   - Run long jobs in the background, logging to files.
   - Keep the project under 40 GB (`df -h .` at each milestone).
5. **Blocked actions.** If an action gets blocked, don't retry it unchanged. Pick an alternative or skip it, and log what happened.
6. **Subagents.** Use them for the red-team reviews, and for independent jobs when that saves real time.
7. **Finishing.** When M9 is done, or everything left is blocked, create an empty file named `DONE` in the repo root and commit it. The launcher stops resuming when it sees that file. Never create it earlier.

### Milestones

- **M0, setup (45 minutes or less).**
  - Check the environment and copy and generalize run #1's tools.
  - Pin the upstream source.
  - Build the C oracle in three configurations: default (SSE2), `-DSTBI_NO_SIMD`, and default with ASan/UBSan.
  - Record baselines: the upstream test programs, and the `ref_results.csv` pass count on the C.
  - Inventory every `STBIDEF` function in the header. That inventory is the shim's ABI checklist.
  - Write BENCHMARK.md.
- **M1, core and PNG.**
  - Write the safe Rust crate: shared infrastructure (input abstraction, error type that carries the exact C failure-reason string, output conversion to the requested channel count, 8/16-bit and float paths, vertical flip), zlib inflate, and the PNG decoder.
  - Build the differential harness and get it green on PngSuite and generated cases.
  - Create the first `make demo`, the first report and the first MORNING.md, then tag. If the night ends here, I still have a demo.
- **M2, drop-in shim.**
  - Export every `STBIDEF` symbol. Formats not translated yet return NULL with failure reason `"not translated"`. The scorecard counts those as unsupported, never as passes.
  - The shim owns the global and thread-local flag state and the thread-local failure reason. The core has no global state; configuration is passed explicitly.
  - Support memory, `FILE*` and callback input. Allocate returned pixels with the C allocator, so callers who call `free()` directly instead of `stbi_image_free()` still work.
  - Compile the upstream test programs against the shim.
  - Build the interop check (rule 15).
  - Write a threaded differential test: N threads, each with a different thread-local flip setting, decoding concurrently. Compare against the C.
- **M3, PNG evidence stack.** Fuzzing, mutation testing, benchmarks against C, the c2rust comparison, and the full HTML report. The result is one complete vertical slice.
- **M4, red team #1.** Review the PNG slice and the shim (rule 21). Fix systemic harness problems now, before they get copied into other formats.
- **M5, JPEG.** Cover baseline and progressive, every chroma subsampling and upsampler path, restart markers, CMYK/Adobe transforms and grayscale. Build the differential, fuzzing, mutation and benchmark evidence. Settle the SIMD question empirically (rule 10).
- **M6, GIF, BMP and TGA.** Include `stbi_load_gif_from_memory` (frames, delays, disposal), with full evidence.
- **M7, PSD, HDR, PIC and PNM.** Include the float API and the HDR↔LDR gamma/scale settings, with full evidence. This milestone is the first to drop if time is short.
- **M8, whole-library evidence.**
  - Final fuzzing on the final tree, with the budget split evenly across format families.
  - Mutation testing on the full core.
  - Mutation testing on the shim, if time allows.
  - The threaded test at scale.
  - Final benchmarks.
  - Optional Kani proofs, only for pure functions where they add real value (for example the Paeth predictor, YCbCr conversion, or the Huffman table build against the c2rust output, with stated bounds).
- **M9, red team #2 and final polish.**
  - Run red team #2 on everything.
  - Finish PLAYBOOK.md (including the reuse measurement), the report, MORNING.md and README.md.
  - Create `DONE`, then make the final commit.

### Translation rules

8. **Core crate.**
   - Begin it with `#![forbid(unsafe_code)]`. No dependencies at all, no build.rs, no `#[path]` or `include!` of outside code.
   - Make it idiomatic: no raw pointers; use slices, enums and `Result`, and an input trait or byte-source type instead of callbacks.
   - The whole workspace (core, shim, harness, tools crates) must pass `cargo clippy --all-targets -- -D warnings`.
   - Unsafe code is allowed only in the shim, and every unsafe block needs a `// SAFETY:` comment stating its invariant.
   - `make verify` enforces all of this automatically and fails on any violation. That includes these anti-cheating checks: no C linked into or called from the core, no `cc`/`bindgen`/`libc`/`-sys` dependencies in the core, and c2rust output used only as a baseline. The test oracle is always the original C.
9. **Preserve behavior exactly.** That covers:
   - pixels, width, height and channel count
   - return values
   - the exact `stbi_failure_reason()` string on every error path
   - `STBI_MAX_DIMENSIONS` and every size-overflow check
   - `stbi_info*` and `stbi_is_hdr*` results
   - flip and unpremultiply behavior
   - how many bytes a callback-based load consumes, where that's observable

   Don't add new limits. Where the C has undefined or implementation-defined behavior, document what the Rust does instead.
10. **SIMD.** The oracle is the default C build, which uses SSE2 for JPEG. Measure whether the scalar C (`STBI_NO_SIMD`) and the SSE2 C produce bit-identical output on the whole corpus.
    - If they do, the Rust must match both.
    - If they don't, the Rust matches the scalar C. Document every SSE2 difference as "implementation-defined in C" with counts.

    The core cannot use `std::arch` (it is unsafe). Report what that costs in speed.
11. **Classify every divergence** in `evidence/stb_image/divergences.md` as one of:
    - a translation bug (fix it)
    - C undefined or implementation-defined behavior (document it)
    - a deliberate fix (document and justify it)

    No silent fixes, no special-casing inputs, and never weaken or delete an upstream test.
12. **Hostile input.** If the sanitized C crashes or reports an error on an input, the harness must survive it: run oracle cases in a forked or subprocess worker, not in-process. The Rust must return an error and must never panic, abort or allocate without bound. Treat any Rust panic on any input as a translation bug. Each such C crash is a FINDINGS candidate (rule 19), and the Rust behavior there is a "deliberate fix".

### Verification (this is the product)

13. **Differential testing.** Write a harness that links the original C (sanitized) and the Rust core, and compare every output field in rule 9.
    - **Every corpus file:** for each one, run every requested channel count (0–4), the 8-bit, 16-bit, float and info APIs, and flip on and off.
    - **Generated cases:** valid images generated through `stb_image_write` (compiled in C) and through your own generators for formats it can't write.
    - **Structure-aware mutations:**
      - PNG chunks with recomputed CRCs
      - JPEG segments and markers
      - GIF blocks
      - header fields set to boundary values
      - truncations at every offset of small files
    - **Callback-input sequences:** random read sizes, short reads, early EOF and skip calls.
14. **Upstream tests.**
    - Run upstream test programs and the `ref_results.csv` regression against the C and against the shim.
    - Programs that define `STB_IMAGE_IMPLEMENTATION` themselves get a public-header-only build so they link to the shim.
    - Programs that need internals are reported separately as "internal", not as passes or as failures.
    - Count a test program with zero test cases as zero, not as a pass.
15. **Interop check (independent of the harness).** `make interop` builds one small C program from upstream source only. It loads an image and writes the raw pixels, dimensions, channels and failure reason to a file. Build it twice: once with the C implementation and once linked to the shim, and confirm with `nm` that the second one contains Rust symbols and no C decoder. Run both over every corpus file and compare the outputs byte for byte. It must not use any harness code.
16. **Pre-registration.** Before translating anything, write the following into BENCHMARK.md, along with how each is measured and what counts as failure, per format family. Don't change any of it after seeing results unless you log why under Amendments.
    - **Core:** zero `unsafe`. Shim: count unsafe lines and justify each one.
    - **Upstream:** 100% of the public-API upstream tests and `ref_results.csv` rows that pass on the C must pass on the shim.
    - **Differential:** at least 1,000,000 generated or mutated cases per format family that M5–M7 reach, plus 100% of corpus files under every API and setting combination, with zero unexplained divergences.
    - **Fuzzing:** at least 30 minutes per format family, with time (not executions) split evenly and executions reported per target. Zero unexplained divergences, crashes or panics.
    - **Harness strength:** a cargo-mutants score of at least 80% on the core. Before any mutant runs, run the harness on the unmutated tree and abort if it fails. Build with debug info. Report the score both with timeouts counted as caught and with them excluded, and list every surviving mutant.
    - **Performance:** median within 1.5x of the C, for each format.
      - PNG is compared against the default C build.
      - JPEG is compared against the `STBI_NO_SIMD` C build for pass/fail, and against the SSE2 build as a reported number.
      - Same optimization level on both sides. State the LTO and flags used in the report.
      - Never claim "faster than C" unless flags are at parity.
    - **Versus c2rust:** unsafe functions and lines, raw-pointer uses, clippy warnings, lines of code, test pass rate and speed.
17. **Evidence hygiene.**
    - Every number in the report and in MORNING.md must come from a script that reads raw logs in `evidence/`. `make report` regenerates everything, with no hand-typed metrics.
    - Each verify run truncates its evidence files and writes `stamp.txt` with the git SHA and a dirty-file list. The report refuses to mix results from different revisions.
    - A clean negative result is acceptable. A misleading positive result is not.
18. **Concurrency.** The threaded test compares per-thread outputs against C runs with the same per-thread settings. It also checks that one thread's failure reason never leaks into another thread.
19. **Bugs in the original C.** If a sanitizer or a divergence exposes a real bug in the upstream C:
    - Minimize a reproducer.
    - Search the upstream issue tracker for duplicates (read-only). Label each finding "known upstream (#N)" or "no duplicate found (search terms used)". Claim novelty only for the second.
    - Write it up in FINDINGS.md.

    Do not open issues or PRs, and do not post anywhere. I'll decide on disclosure.
20. **Sourcing.** Tag factual claims in the docs as `[fetched: URL]` or `[memory]`. License facts come from the LICENSE files themselves.
21. **Red team.**
    - Spawn a fresh subagent that gets only the repo, not your reasoning.
    - Have it try to break the claims, looking for:
      - harness bugs that hide divergences
      - input spaces never generated
      - tests that can't fail, including a mutation score inflated by a failing baseline (a problem run #1 had)
      - unsafe code reachable from the core
      - comparisons that aren't against the C
      - numbers that don't trace back to evidence
      - global-state or thread-local bugs in the shim
      - drop-in gaps (allocator, `FILE*` position after load, missing symbols)
    - It must also run `make interop` itself.
    - Record findings and responses in REVIEW.md, and fix what you can.

### Safety

22. Work only inside this project directory, plus the Cargo and rustup caches. `~/overnight-rust` is read-only.
    - Network use is limited to fetching crates and reading documentation and issue trackers.
    - Don't delete anything you didn't create.

## OUTPUT FORMAT

**Layout**

```
targets/stb_image/upstream/   pinned C source (read-only)
targets/stb_image/core/       safe Rust crate
targets/stb_image/shim/       C-ABI drop-in replacement
targets/stb_image/harness/    differential tests (forked oracle workers)
targets/stb_image/interop/    harness-independent interop program
targets/stb_image/fuzz/       cargo-fuzz targets, one per format family
targets/stb_image/bench/      criterion benchmarks
targets/stb_image/proofs/     optional Kani proofs
tools/                        pipeline scripts (generalized from run #1)
evidence/                     raw logs and results (source of every number)
report/index.html             generated report
```

**Commands**

- `make verify TARGET=stb_image`: the full pipeline, including the anti-cheating checks.
- `make interop`: the harness-independent check (rule 15).
- `make report`: regenerates `report/index.html` from `evidence/`.
- `make demo`: a 60-second live demo. It decodes the whole corpus through the C and through the Rust shim with a per-format pass table, runs 100,000 mutated hostile inputs, shows any inputs where the sanitized C crashed and the Rust returned a clean error, and prints a clean, colored summary.

**Documents**

- **`report/index.html`.** One self-contained file with no external requests. It must work from file://. It contains:
  - a scorecard per format
  - a function table (C and Rust line counts; status for differential testing, fuzzing and mutation testing)
  - a side-by-side C/Rust viewer
  - the divergence log
  - the SIMD analysis
  - the unsafe map (shim only)
  - performance and c2rust charts
  - the engine-reuse table
  - findings and residual risks
- **`MORNING.md`.** One screen. Line 1 is a one-sentence verdict. Then:
  - script-generated headline numbers per format
  - how to see the demo, in two commands
  - what was skipped or failed, and why
  - the top 3 risks
  - what's next
  - a five-sentence pitch aimed at a game-engine or security lead
- **`PLAYBOOK.md`.** The translate → verify → repair loop as it would be automated with an LLM API, with per-function stats from the translation log and the engine-reuse measurement.
- **Also:** `BENCHMARK.md`, `DEVLOG.md`, `RESUME.md`, `REVIEW.md`, `README.md`, and `FINDINGS.md` if it's needed.

When you finish, or stop because everything left is blocked, print a ten-line summary covering the milestones reached, the headline numbers per format, and where to look first.
