# Divergence log (rule 11)

Every difference between the original C and the Rust core/shim, classified as
**translation bug** (fixed), **C UB / implementation-defined** (documented), or **deliberate fix** (justified).
No divergence on the translated formats is currently unexplained.

| id | class | description | where it shows | Rust behaviour |
|---|---|---|---|---|
| D-1 | C implementation-defined (uninitialised read) | `stbi__zhuffman` tables and the PNG `palette[1024]` live on the C stack uninitialised; entries never written by the stream are read when a palette index is >= PLTE length or a zlib code table is incomplete | the oracle runs with zero-initialised stack/heap (`-ftrivial-auto-var-init=zero`, `malloc_fill_byte=0`); a second oracle with pattern-initialisation detects inputs whose C result depends on those bytes (counted as `uninit_dep` in the report) | all such memory is zero-initialised |
| D-2 | deliberate fix | `stbi__zexpand` loops forever when the initial output size is 0 (`limit *= 2` stays 0); reachable only through the public `stbi_zlib_decode_malloc_guesssize*` with `initial_size == 0` | zlib API with initial_size 0 (not generated: the C hangs) | starts from limit 1 |
| D-3 | deliberate fix | the C patches the offending chunk type into one `static` buffer shared by all threads when it reports "XXXX PNG chunk not known" (data race; upstream's own comment says "not threadsafe") | `make threaded`: C leaks the other thread's chunk name into `stbi_failure_reason()`; the shim keeps a per-thread buffer | per-thread buffer, no leak |
| D-4 | C UB (benign) | `memcpy(NULL, p, 0)` in `stbi__getn` when a PNG has a zero-length IDAT chunk before any IDAT data (UBSan nonnull-attribute) | see FINDINGS F-1 | no UB |
| D-5 | documented API difference | negative `len` in `stbi_*_from_memory` is treated as an empty buffer (C computes `buffer + len` with a negative length); a callback returning a count outside `[0, size]` is clamped; NULL out-pointers are skipped (C dereferences x/y) | shim only | defined behaviour |
| D-6 | documented | the shim copies decoded pixels into `malloc`ed memory (so `free()` works); the C returns the decoder's own buffer | allocator parity | one extra memcpy |

## 2026-10-17 - freeze stop: runs 2 and 3 diverged

* `png_gen1m.jsonl`: **273 divergences** in 991,566 compared (270 `c_uninit_but_rust_differs_elsewhere`), 0 Rust panics; repro files in `divergences/png-1m/`.
* `jpeg_gen1m_v01.jsonl`: **1 divergence** in 990,291 compared, 0 panics; repro `divergences/jpeg-1m/div_jpeg_2a05593a1a2d9b5a_1.bin`.
* Both result files are committed unchanged. **No 1M re-run until the operator approves a fix.**
* PNG diagnosis: the `release_nosimd` oracle already has a zero-initialised heap (`STBI_MALLOC=calloc`) but not a zero-initialised **stack**; rebuilding it with `-ftrivial-auto-var-init=zero` turns 10 divergences per file into 0 on the same repro files. The Rust core matches both zero-init C builds - the C reads uninitialised stack.
* JPEG diagnosis: **not** `is_cb_prefix_quirk`. The C decoded 51x44 from the 1-byte/64-byte callback schedule while Rust returned `unknown image type` after 130 of 502 bytes; the quirk guards require Rust `not translated`, or both sides null with a lone `src_pos` difference. The exact request (`mode=cb`, `sched=[1,64]`) is generator-only and cannot be replayed by the CLI yet.
* Full evidence: `FREEZE_STOP_20261017.md`.
