# Freeze stop, 2026-10-17: runs 2 and 3 diverged

Per A8, a divergence stops the freeze. Both result files are committed **unchanged** (`9256773`):

| run | compared | divergences | Rust panics | notes |
|---|---|---|---|---|
| run 2, PNG 1M (`png_gen1m.jsonl`) | 991,566 | **273** | 0 | 270 classified `c_uninit_but_rust_differs_elsewhere`; repro files in `divergences/png-1m/` |
| run 3, JPEG 1M (`jpeg_gen1m_v01.jsonl`) | 990,291 | **1** | 0 | repro `divergences/jpeg-1m/div_jpeg_2a05593a1a2d9b5a_1.bin` |

Protocol note for the record: the lock reads `no lock` right now. If runs 2-3 were executed with it off, that belongs in the log as a protocol gap; if it was turned off after the stop, nothing to do. Not assumed either way.

## PNG: the heap is already zeroed; the stack is not

**The stated target's heap requirement is met.** `build_worker.sh:27` builds `worker_release_nosimd` with `-O2 -fwrapv -DSTBI_NO_SIMD` **and** `-DSTBI_MALLOC(sz)=calloc(1,(sz))` - a zero-initialised heap. What it does **not** have is `-ftrivial-auto-var-init=zero`, so the **stack is not initialised** (the sanitized oracles do zero it).

Decisive replays, two repro files through the standard request set (84 requests each):

| oracle | divergences per file |
|---|---|
| `worker_release_nosimd` as committed | **10** (both files) |
| the same build **plus `-ftrivial-auto-var-init=zero`** (heap unchanged, stack zeroed) | **0** |
| sanitized default (`asan_zero`) | 0 |

**Conclusion:** the C reads uninitialised **stack** memory in the PNG path; the Rust core is deterministic and matches both zero-initialised C builds. `c_uninit_but_rust_differs_elsewhere` is therefore a **misclassification for this reference**: the byte masking is derived from the sanitized zero/pattern pair (stack init differs), but the reference outcome comes from a build whose stack garbage is neither pattern - so masking cannot cover the bytes that actually differ.

**Recommendation (no change made):** either (a) build `worker_release_nosimd` with `-ftrivial-auto-var-init=zero` as well, i.e. widen the stated target to "zero-initialised heap **and** stack", and record that in `BENCHMARK.md` and the README; or (b) keep the release build for speed/SSE2 and run differentials against the sanitized zero-init build. (a) is one flag; it changes the oracle, so it needs a new revision and a re-run of run 2.

## JPEG: not the quirk, and not reproducible from the CLI

The sample: `op=loadf req_comp=3 ... mode=cb sched=[1, 64] len=502 | null_result c=false rust=true; x c=51 rust=-12345; y c=44; comp c=1; failure_reason c=Some("no SOI") rust=Some("unknown image type"); src_pos c=502 rust=130; pixels len c=26928 rust=0`.

**Replay result:** the 84-request corpus set gives **0 divergences on both** `release_nosimd` and the default oracle, and `sbdiff replay` prints every `loadf` request it generates as identical. The exact request is outside the CLI's set - it is a generator-only request (`mode=cb`, `sched=[1,64]`) from `genjpeg`. Reproducing it exactly needs a `--op/--mode/--sched` replay option; **not added, and no harness change was made.**

**Does `is_cb_prefix_quirk` apply? No - and why is visible in its guards** (`targets/stb_image/harness/src/compare.rs:77`): it requires `mode == MODE_CB`, `op <= OP_LOADF`, and then either

1. Rust's outcome is null with reason **`not translated`**, or
2. for `loadf`: the diff is exactly one `src_pos` entry, **both sides null**, and re-asking as `load8` answers `not translated`.

Here the C **decoded** (`null_result=false`, 51x44, 26,928 bytes of pixels) while Rust returned null with reason **`unknown image type`** (not `not translated`), and the differences are null/x/y/comp/reason/pixels - not a lone `src_pos`. Neither branch matches, so it was not filtered. That is correct behaviour of the filter: this is **not** the untranslated-loader quirk, it is a case where the C consumed all 502 bytes and decoded and Rust consumed 130 and gave up. **Treat it as a real Rust divergence in the callback path until a targeted replay proves otherwise.**

## What was and was not changed

No harness source, worker source or oracle build was modified. The zero-stack worker was built into `/tmp`, swapped into `build/stb_image/workers/` for the two replays only, and the original binary was restored byte-for-byte from a backup.

**Not done, waiting on the operator:** no 1M re-run, no fix, no threshold change.

## Result 1 - all 273 repro files on the zero-stack build

Every file in `divergences/png-1m/` replayed through the standard 84-request set:

| oracle | files | files with any divergence | total divergences |
|---|---|---|---|
| `worker_release_nosimd`, plain | 273 | **186** | **2,122** (counted by replaying every file, not extrapolated) |
| same build + `-ftrivial-auto-var-init=zero` | 273 | **0** | **0** |

Both rows are counted over all 273 files. Stack initialisation explains the entire class: 2,122 diverging requests across 186 inputs become zero. (The 273 in run 2 is the number of diverging *requests* in the 1M run; the 273 repro files are the saved inputs, and replaying each through 84 requests is what yields 2,122.)

## Result 2 - MSan: the uninitialised value is in stb_image.h, not worker.c

Built `worker.c`-equivalent load calls under `-fsanitize=memory -fsanitize-memory-track-origins=2`, forcing the loaded pixels through a branch so MSan had to report:

```
WARNING: MemorySanitizer: use-of-uninitialized-value
  #0 main (the branch on pixel bytes)
  Uninitialized value was stored to memory at
    #0 stbi__convert_format         stb_image.h:1785:35
    #1 stbi__do_png                  stb_image.h:5278:22
  Uninitialized value was stored to memory at
    #0 stbi__expand_png_palette     stb_image.h:4972:15
    #1 stbi__parse_png_file         stb_image.h:5229:21
  Uninitialized value was created by an allocation of  palettе  in the stack frame
    #0 stbi__parse_png_file         stb_image.h:5080:4
```

The source is `stbi_uc palette[1024]` in `stbi__parse_png_file` (`stb_image.h:5080`): PLTE fills only `pal_len` entries, and `stbi__expand_png_palette` (4972) indexes with every pixel value, so an image whose indices exceed the declared palette length reads uninitialised stack. **It is stb_image.h, not worker.c** - recorded as finding **F-5** in `FINDINGS.md`, an upstream candidate (the operator files upstream reports).

Consequence for decision 9: widening is still right, and now for a stated reason - the C reference is non-deterministic because the C itself reads uninitialised stack. Registered as **A10** (A9 is the TRACTOR corpus pre-registration; the label collides, so the next free number is used).

## Result 3 - the JPEG divergence is TGA, an untranslated format

A probe that reproduces the exact request (callbacks, schedule alternating 1 and 64 bytes, `stbi_loadf`, `req_comp=3`) reports:

```
tests png=0 bmp=0 gif=0 psd=0 pic=0 jpeg=0 pnm=0 hdr=0 tga=1
loadf ok x=51 y=44 comp=1 reason=no SOI pos=502
```

**The C loader that produced 51x44 is TGA** - the last and weakest test in `stbi__load_main` (stb itself calls it a crappy test). TGA is **not translated** in this project, so the correct classification is unsupported, not a divergence. This is a **harness classification gap, not a Rust bug**.

Why the quirk filter did not catch it: `is_cb_prefix_quirk` (`compare.rs:77`) fires only when (a) Rust says `not translated`, or (b) for `loadf`, both sides are null with a lone `src_pos` difference and a re-ask as `load8` says `not translated`. Here the C **succeeded** through an untranslated loader, so (b) cannot match, and Rust said `unknown image type`, not `not translated`, so (a) cannot match either. The outcome family is computed by `family_of()` in `worker_core.h` (a byte probe over the input), not from the loader that actually ran - which is how a successful TGA load was compared as if it were a translated family. Parked as decision 11: classify by the loader that ran, or treat an untranslated-loader success as unsupported.

## Protocol gaps to record (operator asked)

1. **Runs 2 and 3 ran without `MEASUREMENT_LOCK`.** A8 requires the lock on from before run 2; the lock reads `no lock` and no lock window was recorded. The results stand as measurements, but the A8 protocol was not followed for them, and that belongs in the freeze record.
2. **The OOM replay (A8 run 1) has no result.** Run 1 was not executed before runs 2-3, so the out-of-memory criterion remains unmeasured; the 839-byte artifact and the `--file` path are ready (`evidence/stb_image/oom/oom-6b0c7bc3`).
