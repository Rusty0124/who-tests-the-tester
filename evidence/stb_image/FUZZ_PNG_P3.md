# PNG differential fuzzing and OOM triage (Phase 3, T2)

## Run
* Log: `evidence/stb_image/fuzz_png_p3.log` (new file). Target `fuzz_png` (`targets/stb_image/fuzz`), launched by the same command line `tools/fuzz.sh` uses for one target: `-fork=2 -timeout=20 -rss_limit_mb=6144 -max_len=4096 -ignore_crashes=1 -dict=png.dict`, `ASAN_OPTIONS=allocator_may_return_null=1:detect_leaks=0:max_allocation_size_mb=3072:malloc_fill_byte=0:max_malloc_fill_size=2147483648`; seeds from `fuzz/make_seeds.py png`. (`tools/fuzz.sh` itself starts every target at once, so the one target was launched by hand with its arguments.)
* Duration: `-max_total_time=1860` s, wall 2026-10-10 00:16:19 to 00:47:27 (31 min). Nothing else ran at the same time.
* Executions: about 9.94 million (last cumulative counter line `#9942119 … time: 1861s`; libFuzzer fork mode does not print final stats). Coverage at the end: cov 1912, ft 6086, corpus 958.
* Result: **0 crashes, 0 timeouts, 0 OOMs** (`oom/timeout/crash: 0/0/0` on the last line; `artifacts: 0`).
* Oracle: the upstream C compiled in-process, `clang -O1 -g -w -fno-strict-aliasing -fsanitize=address -fno-omit-frame-pointer -ftrivial-auto-var-init=zero -fwrapv -DSTBI_NO_SIMD` (flags copied from `fuzz/build.rs`), against the Rust core (`fuzz/src/lib.rs::fuzz_one`, with the family prefilter and the callback-prefix rule).
* Scope: PNG family only, inputs up to 4096 bytes; large-dimension behaviour is therefore only reached through small compressed inputs.

## Triage of the three existing artifacts (`targets/stb_image/fuzz/artifacts/fuzz_png/oom-*`, made 2026-10-07 by the 10-minute run)
Replay: `tools/p3_replay` (decodes the artifact exactly as `fuzz_one` does), once for the Rust core in its own process and once for the C worker `worker_release_nosimd` (plain `-O2 -fwrapv -DSTBI_NO_SIMD`, no sanitiser) as a child process; peak RSS = `resource.getrusage(RUSAGE_CHILDREN).ru_maxrss` of a fresh Python process per measurement (raw output: `evidence/stb_image/fuzz_png_p3_triage.txt`). The current fuzz binary was also run on each artifact (`-rss_limit_mb=6144 -timeout=20`).

| artifact | size | declared | request | C (plain) peak RSS / result | Rust peak RSS / result | fuzz binary now | class |
|---|---|---|---|---|---|---|---|
| `oom-08accb72` | 3251 B | PNG 1024×1024, 8-bit gray | load8, req_comp 4, flip | 12.2 MB; fails "bad huffman code" | 12.4 MB; identical | exits 0, 64 MB | (c) not reproducible |
| `oom-1c1f8ba7` | 617 B | PNG 32×32, 16-bit RGB | loadf | 12.4 MB; fails "unknown image type" | 12.4 MB; identical | exits 0, 347 MB | (c) not reproducible |
| `oom-954394a8` | 332 B | no PNG signature; C detects family 8 (TGA), declares 52100×8733×4 | load16, callback mode | **1.78 GB**, then "outofmem" (2.9 s) | 12.4 MB; "not translated" (TGA is not translated) | exits 0 in 0 ms (the prefilter now skips non-PNG inputs) | (c) C-side large allocation on a non-PNG input |

Reading:
* None of the three is a Rust defect: in no case does Rust allocate more than C, or allocate where C refuses. Nothing is added to FINDINGS.md.
* `oom-954394a8`: the artifact is a TGA-shaped input. The fuzz driver of 2026-10-07 had no family prefilter (it was added in commit 823c7e7, 2026-10-07 03:00, after the artifacts at 00:47–00:55), so the sanitised C decoded it: a ~3.6 GB request (52100×8733×4 samples at 16 bit) under ASan plus its shadow memory exceeds the 6 GB RSS limit. The plain C needs 1.78 GB before it reports "outofmem". It is a legitimate large allocation by the C on a format Rust does not decode.
* `oom-08accb72`, `oom-1c1f8ba7`: the declared sizes are small and neither side uses more than 13 MB. I could not reproduce the OOM, neither with the replay tool nor with today's fuzz binary. The cause is therefore not established; the likeliest explanation is accumulated RSS of the long-running fuzz process (ASan quarantine and the C side's memory on error paths, `detect_leaks=0`) of the earlier 10-minute run, whose driver differed from today's. That is an inference, not a measurement.
* The 31-minute run under the current driver produced no OOM at all, which fits that reading, but does not prove it.
