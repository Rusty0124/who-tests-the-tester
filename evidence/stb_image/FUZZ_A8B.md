# FUZZ_A8B: the three JPEG fuzz artifacts (2026-10-20)

## Scope

The JPEG fuzz run produced two OOM artifacts and one slow-unit artifact. PNG was clean. This report measures the three
artifacts against the stated C reference, the Rust core and the shim. No fuzz run was repeated and no code was changed.

VERDICT: criterion 4 passes on measurement (C and core match in result and RSS).

## Method

- /usr/bin/time is not installed on this host. Peak RSS is from wait4 ru_maxrss (KiB on Linux), the same field GNU
  time -v reports. User and system time come from the same rusage record.
- The 6 GB cap is RLIMIT_AS (6144 MiB) applied to the child. The fuzzer's -rss_limit_mb=6144 is an RSS limit on the
  combined process; RLIMIT_AS is the closest per-process rlimit available here.
- C reference: clang -O2 -fwrapv -DSTBI_NO_SIMD, upstream stb_image.h (release_nosimd).
- Rust core and shim: the current core/shim crates; the shim is the C-ABI path.
- Each artifact is 8 control bytes + payload. The control header was parsed exactly as the fuzz target does:
  op = data[0] % 8, req_comp = data[1] % 6, flags = data[2] & 7, mode = data[3] & 1; payload = data[8..].
  All three are mode 0 (memory input).
- The measurements are in evidence/stb_image/fuzz_a8b_measurements.json; the table below is also in
  evidence/stb_image/fuzz_a8b_table.txt.

## Combined-process check (measured)

The fuzz_jpeg binary was run on each OOM artifact alone with -rss_limit_mb=6144 and -runs=1:

| artifact | peak RSS | exit | result |
|---|---|---|---|
| oom-4333b1d1cf00649b4997412bdc30531f68b40464 | 8,422.0 MiB (8.22 GiB) | 71 | SUMMARY: libFuzzer: out-of-memory |
| oom-a8bfdb8c6d4f61932d5cbe4c7d8f82298e591112 | 6,278.6 MiB (6.13 GiB) | 71 | SUMMARY: libFuzzer: out-of-memory |

This is measured, not inferred. The per-implementation C and core runs are 1.36/0.89 GiB, but the fuzz binary
(C + core + ASan in one process) peaks above the 6 GB RSS limit and aborts with libFuzzer's out-of-memory.
The shim is 2.00x the core but is not part of the fuzz target.

## Artifacts

4229ac9e3123454494d34070e8ff591e8a4a89a2790685dddfa0bccc69d2994b  oom-4333b1d1cf00649b4997412bdc30531f68b40464
e67bea44be87d4a5b1d31b24c6188b3e1e460cabe9805f1c1777b167cc01867b  oom-a8bfdb8c6d4f61932d5cbe4c7d8f82298e591112
15575880d6c61d98b575b3659678b39e4904c5832462e5fe174d25d9afbdcd1f  slow-unit-8d622564d2eeddb7314e8e01c8b5cee6b30ea589

## Measurements

| artifact | impl | info dims (w x h, comp) | no limit: result / RSS MiB | 6 GB cap: result / RSS MiB |
|---|---|---|---|---|
| oom-4333b1d1cf00649b4997412bdc30531f68b40464 | c | 16952x21072, 3 | success / 1364.7 | success / 1364.7 |
| oom-4333b1d1cf00649b4997412bdc30531f68b40464 | core | 16952x21072, 3 | success / 1365.5 | success / 1365.4 |
| oom-4333b1d1cf00649b4997412bdc30531f68b40464 | shim | 16952x21072, 3 | success / 2728.1 | success / 2728.1 |
| oom-a8bfdb8c6d4f61932d5cbe4c7d8f82298e591112 | c | 61701x15105, 1 | success / 890.9 | success / 891.0 |
| oom-a8bfdb8c6d4f61932d5cbe4c7d8f82298e591112 | core | 61701x15105, 1 | success / 891.6 | success / 891.7 |
| oom-a8bfdb8c6d4f61932d5cbe4c7d8f82298e591112 | shim | 61701x15105, 1 | success / 1780.4 | success / 1780.5 |
| slow-unit-8d622564d2eeddb7314e8e01c8b5cee6b30ea589 | c | 65292x14079, 1 | error:outofmem / 878.6 | error:outofmem / 878.6 |
| slow-unit-8d622564d2eeddb7314e8e01c8b5cee6b30ea589 | core | 65292x14079, 1 | error:Some(Msg("outofmem")) / 879.5 | error:Some(Msg("outofmem")) / 879.5 |
| slow-unit-8d622564d2eeddb7314e8e01c8b5cee6b30ea589 | shim | 65292x14079, 1 | error:outofmem / 879.5 | error:outofmem / 879.5 |

- oom-4333b1d1cf00649b4997412bdc30531f68b40464: matches C: C 1364.7 MiB and core 1365.5 MiB are both under 6 GB; the fuzzer OOM is the combined C+core+ASan process, not a Rust-only OOM. The shim is 2728.1 MiB (2.00x core), also under the cap.
- oom-a8bfdb8c6d4f61932d5cbe4c7d8f82298e591112: matches C: C 890.9 MiB and core 891.6 MiB are both under 6 GB; the fuzzer OOM is the combined C+core+ASan process, not a Rust-only OOM. The shim is 1780.4 MiB (2.00x core), also under the cap.
- slow-unit-8d622564d2eeddb7314e8e01c8b5cee6b30ea589: matches C: all three return outofmem (size guard) at ~879 MiB; the float output would be 3.67 GB, above the int size guard. Timing: C 0.179 s, core 0.486 s, shim 0.486 s (2.72x); no crash/divergence/OOM, so no criterion-4 stop.

## Verdicts

The two OOM artifacts are not a Rust-only OOM. C release_nosimd and the Rust core both decode the image and allocate
the same output (about 1.36 GiB and 0.89 GiB); both are well under the 6 GB cap. The fuzzer OOM is measured as the combined
in-process C + Rust + ASan footprint, which is the fuzzer's memory budget, not a single-implementation allocation.
The shim uses 2.0x the core (about 2.73 GiB and 1.78 GiB), still under the cap; it is the C-ABI conversion path, not
the core path the fuzz target exercises.

The slow-unit is a size-guard path, not an allocation: 65,292 x 14,079 x 4 bytes is 3.67 GB, above the C int size
guard, so C, core and shim all return outofmem at about 879 MiB. Timing is C 0.179 s, core 0.486 s, shim 0.486 s
(2.72x). There is no crash, divergence or OOM in this case, so it is not a criterion-4 stop; it is a timing observation.

## Criterion 4

For these three artifacts the per-implementation comparison finds no Rust-only defect: C and the core match in result
and peak RSS, and the fuzzer's two OOMs are the combined C+Rust+ASan process, measured at 8.22 GiB and 6.13 GiB. The slow-unit is a size guard with a
2.72x timing difference. The fuzzer's 6 GB limit is not a per-implementation limit; the measurements show the image
itself needs about 1.36 GiB (artifact 1), 0.89 GiB (artifact 2) and is rejected by the int size guard (slow-unit).
No fix was made and no fuzz run was repeated.
