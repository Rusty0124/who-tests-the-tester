Verimun

Code and evidence for "Who Tests the Tester? Measuring Differential Testing of an LLM-Assisted C-to-Rust Translation" (ReCode 2027).

An experiment in testing an AI-assisted C-to-Rust translation where the evidence is the product. The target is stb_image.h v2.30 (upstream commit 2c980bb). The question: can AI coding agents, running unattended, translate a real C library into safe Rust and produce evidence that the Rust behaves the same as the C?

Status: research artifact for the paper above, not a finished product, no formal equivalence argument. Nothing here has been reviewed by an outside party.

Raw logs and run outputs under evidence/ are unedited: they carry the build machine's own paths and the working shorthand "c2r" (C-to-Rust), used throughout development before this repo took the Verimun name.

What is translated

The JPEG and PNG decoders, into a Rust core (#![forbid(unsafe_code)]) behind a C-ABI shim of 43 symbols. Other formats (GIF, BMP, TGA, PSD, HDR, PIC, PNM) are not translated. There is no C fallback in the shim: a load of an untranslated format returns NULL and sets the failure reason to "not translated"; the original C decoder is not run. The upstream run confirms this for BMP, PGM and PPM.

What the evidence says (freeze-era files only)
evidence	result
Interop: Rust shim vs original C, 300 fixed files + 400 generated JPEGs (2026-10-20)	683 of 683 supported files byte-identical. The reference is clang -O2 -fwrapv -DSTBI_NO_SIMD; plain malloc/free, no custom allocator.
Mutation testing (cargo-mutants, A8b)	A8b: 2,725 registered; 2,357 caught, 141 missed, 26 hangs, 201 unviable; raw 94.41 / 94.36 / 93.38; equivalents-out (E only) 94.64 / 94.58 / 93.61; 117 real gap, 6 equivalent, 23 untestable at scale, 21 unconfirmed; 10/30 prior wrong-call rate on E claims. Details: evidence/stb_image/MUTATION_A8B.md. cargo-mutants' baseline test ran the core package only; every mutant was built and tested against core and harness (debug.log, baseline.log).
Differential: PNG a13b	1,011,414 compared, 0 divergences, 0 unsupported; 1,011,414 cases
Differential: JPEG a13b	1,010,145 compared, 0 divergences, 32 unsupported; 1,010,177 cases
Shim differential	not run at freeze (the Phase-B runs are core-only; the shim is covered by interop, threaded and upstream tests, not by a shim-vs-C differential)
libFuzzer differential (A8b, 30 min per family)	PNG 13,621,623 execs, 0 crashes, 0 OOM, cov 1846; JPEG 2,920,253 execs, 0 crashes, 2 OOM, cov 2110. Logs: evidence/stb_image/a8b_fuzz_png.log and a8b_fuzz_jpeg.log. The JPEG OOMs are harness memory-budget artifacts: libFuzzer hit its RSS cap in the combined C+Rust process, not a decoder crash (FUZZ_A8B.md; combined-process libFuzzer RSS cap, not a decoder crash).
PNG speed (A8b, bench profile)	median Rust core / C -O2 1.23× (n=14, 3 over 1.5×)
JPEG speed (A8b, bench profile)	all 361 decoded files: core/noSIMD 1.38×, core/SSE2 1.52×; shim/noSIMD 1.41×, shim/SSE2 1.57×; real n=2 (1.00×/1.39×), generated n=359 (1.38×/1.52×); 43 skipped
OOM replay (A8b)	C and Rust both return outofmem; criterion 4 passes on measurement
Upstream tests (A8b)	647 shim passes of 675 C passes; 28 unsupported (not translated); 0 shim failures
Lint / anti-cheat (A8b)	SELFTEST PASS; clippy 0 warnings
Where "same as the C" breaks

The C decoder has undefined behaviour on some inputs (signed integer overflow in the JPEG inverse DCT). Equivalence is defined against the freeze build worker_release_nosimd: clang -O2 -fwrapv -DSTBI_NO_SIMD, calloc-initialised heap, plain realloc, and a stack zero-initialised with -ftrivial-auto-var-init=zero. The stack flag is required because the C reads uninitialised stack in the PNG palette path (F-5, FINDINGS.md).

SIMD (SSE2 vs scalar C, gcc): 56 of 404 JPEG files differ, max per-channel difference 255, shape/status differences 0; scalar C aborts on signed overflow (UB) on 13 files, 11 of which also differ. The differential compares Rust with the scalar build, so these are differences between two C builds. Source: evidence/stb_image/a8b_speed_r2/sse2_magnitude_gcc_20261020_122005.txt.

Flags by check: interop C is clang -O2 -fwrapv -DSTBI_NO_SIMD (Rust shim -O1); threaded C and shim are clang -O1 -g -pthread; fuzz C is clang -O1 -g -fsanitize=address -fwrapv -DSTBI_NO_SIMD -ftrivial-auto-var-init=zero.

Disclosures

Compared vs successful decodes: the differential counts compared requests, not only successful decodes; failures and unsupported cases are listed separately.
13 C asserts were excluded from the differential; 31 JPEG-run cases were counted as cb_prefix_took_untranslated_loader; separately, the A6 history has 30 equivalence calls, 10 of which were disproven (evidence/stb_image/MUTATION_A8B.md); the pre-freeze A10 plain build had 273 divergences in 991,566 compared (evidence/stb_image/divergences.md; recorded as history, not counted as freeze evidence); cargo-mutants' baseline test ran the core package only; every mutant was built and tested against core and harness (debug.log, baseline.log); the A6-family baseline is hardened, not blind (evidence/stb_image/MUTATION_A8B.md); testhooks.rs mutants are test-only hooks, not public-API coverage; the slow-unit is C 0.179 s vs Rust 0.486 s; criterion 3 is met by the a13b runs.

Upstream findings

Two bugs in stb_image.h v2.30, found while translating (reported upstream 2026-10-12 as nothings/stb #2012 and #2013; both open, no reply as of 2026-10-15):

stbi_is_16_bit() returns 0 for 16-bit PSD files on GCC and Clang.
stbi_zlib_decode_malloc_guesssize() never returns when initial_size is 0.
Limitations
One library, two formats, a 300-file fixed corpus plus 400 generated JPEGs.
No formal equivalence argument. The evidence is testing, fuzzing and mutation analysis.
Equivalence is defined against one C build because of the undefined behaviour above.
No test covers the deliberate zlib hang fix yet (it is a known survivor).
The C-ABI shim used about 2.00x the core's peak RSS on the two large JPEG fuzz artifacts (2.66 vs 1.33 GiB and 1.74 vs 0.87 GiB), under the 6 GB cap. Open finding (red-team #3); not fixed.
The pre-registration and its amendments are in BENCHMARK.md. Earlier mutation figures were measured with a test suite that no longer exists and are not reported.
Layout

BENCHMARK.md (pre-registered criteria and amendments), evidence/stb_image/ (raw results and reports), targets/stb_image/ (upstream copy, Rust core, shim, harness, corpus), tools/ (run scripts).

Reproduce the checks with make verify-quick and make interop (they need the toolchain recorded in DEVLOG.md; I have not tested them on a clean machine).

License

This project's own code is licensed under either of MIT (LICENSE-MIT) or Apache-2.0 (LICENSE-APACHE), at your option. targets/stb_image/upstream/ is Sean Barrett's stb library, available under his MIT or public-domain terms; see targets/stb_image/upstream/LICENSE. targets/stb_image/corpus/libjpeg-turbo-testimages/ carries its own license file.
