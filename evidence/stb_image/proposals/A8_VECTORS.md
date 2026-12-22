# A8 survivor triage: 24 timeouts, all hangs, all class K

Run: `evidence/stb_image/mutants_run_a8` (full core, 2,725 mutants: 2,500 caught, 0 missed, 24 timeouts, 201 unviable, 0 ICE).
Scope: every entry in `missed.txt` (none) and `timeout.txt` (24). Applied: **nothing** — the A8 ruling publishes gaps as open, not killed before the tag.

## The structural finding (applies to all 24)

H1's per-case time limit is armed only for JPEG-starting inputs:

    if req.data.starts_with(&[0xFF, 0xD8]) && req.op < OP_ZLIB { with_time_limit(CASE_TIME_LIMIT_SECS, 16 << 20, ..) }

So a hang in PNG, HDR, PNM, zlib or the context reader is bounded only by the per-mutant budget (730 s) — which is why these 24 spend the whole budget and are counted as hangs. **One harness change kills all 24 as bounded failures: arm the per-case limit for every op (or add a per-op watchdog in `run_core`), not just JPEG.** Not applied here.

Each entry names the input that reaches the loop plus that bound as the kill mechanism. Every class is **K**: a hang is observable, so none can be E, and cargo-mutants reproduced each as a real 730 s exhaustion.

## Per-mutant triage

- **#1 ctx.rs:224:9 — `Ctx::at_eof -> false`** (K). Loops because every read-to-EOF loop becomes infinite; a truncated PNG never ends the reader loop. Kill test: `OP_LOAD8` on `corpus/testorig.png` truncated at 50%, 2 s bound.
- **#2 info.rs:423:5 — `hdr_gettoken -> vec![0]`** (K). Loops because the HDR header scan compares tokens against the terminating blank; a fixed token never terminates it. Kill test: HDR header `#?RADIANCE` plus a blank line through `OP_INFO`, 2 s bound.
- **#3 info.rs:423:5 — `hdr_gettoken -> vec![1]`** (K). Loops because as #2, different constant. Kill test: same vector.
- **#4 info.rs:429:33 — `&& -> ||` in the flush loop** (K). Loops because the flush keeps reading past the newline; on a 1023-byte line it never exits. Kill test: H01: `-Y` line of exactly 1023 bytes, `OP_INFO`, 2 s bound.
- **#5 info.rs:445:11 — `+= -> *=` in strtol10** (K). Loops because `i *= 1` never advances, so the digit loop spins. Kill test: H03: `-Y  3` (two spaces), `OP_INFO`, 2 s bound.
- **#6 info.rs:456:11 — `+= -> *=` in strtol10** (K). Loops because as #5, the second index loop. Kill test: H03 / H04, 2 s bound.
- **#7 info.rs:523:44 — `&& -> ||` in pnm_skip_whitespace** (K). Loops because the whitespace/comment skip loses its exit condition. Kill test: P5 header with leading spaces and a comment, `OP_INFO`, 2 s bound.
- **#8 info.rs:523:29 — `&& -> ||` in pnm_skip_whitespace** (K). Loops because as #7. Kill test: same.
- **#9 info.rs:523:15 — delete `!` in pnm_skip_whitespace** (K). Loops because as #7. Kill test: same.
- **#10 info.rs:523:35 — `!= -> ==` in pnm_skip_whitespace** (K). Loops because as #7. Kill test: same.
- **#11 info.rs:523:50 — `!= -> ==` in pnm_skip_whitespace** (K). Loops because as #7. Kill test: same.
- **#12 png.rs:503:18 — guard `t == CgBI` -> true** (K). Loops because every chunk routes to the CgBI arm, so the chunk loop stops consuming. Kill test: any PNG with a chunk (corpus PNG), `OP_LOAD8`, 2 s bound.
- **#13 png.rs:503:20 — `== -> !=` (CgBI)** (K). Loops because CgBI never matches; same non-advance. Kill test: same.
- **#14 png.rs:569:20 — `== -> !=` (PLTE)** (K). Loops because PLTE is never recognised, so the palette path never consumes. Kill test: palette PNG (corpus `testorig.png`), `OP_LOAD8`, 2 s bound.
- **#15 png.rs:636:18 — guard `t == IDAT` -> true** (K). Loops because every chunk routes to IDAT, so data and loop advance disagree. Kill test: any PNG, `OP_LOAD8`, 2 s bound.
- **#16 png.rs:636:20 — `== -> !=` (IDAT)** (K). Loops because IDAT is never recognised, so no data is consumed. Kill test: any PNG, `OP_LOAD8`, 2 s bound.
- **#17 png.rs:657:36 — `== -> !=` (`idata_limit == 0`)** (K). Loops because the allocation guard flips, so the IDAT buffer never grows and the loop makes no progress. Kill test: PNG with a non-empty IDAT, 2 s bound.
- **#18 png.rs:745:27 — `& -> |` (interlace bit)** (K). Loops because the bit test changes, so the row loop reads the wrong branch and never advances. Kill test: interlaced PNG, `OP_LOAD8`, 2 s bound.
- **#19 png.rs:745:27 — `& -> ^` (interlace bit)** (K). Loops because as #18. Kill test: same.
- **#20 zlib.rs:82:32 — `<< -> >>` in ZHuffman::build** (K). Loops because the code-length accumulation breaks, so the build loop never terminates. Kill test: `OP_ZLIB` on a corpus PNG's IDAT, 2 s bound.
- **#21 zlib.rs:82:27 — `+= -> *=` in ZHuffman::build** (K). Loops because as #20, count accumulation. Kill test: same.
- **#22 zlib.rs:177:15 — `+= -> *=` in decode_slowpath** (K). Loops because the bit counter never advances, so decoding spins. Kill test: a truncated zlib stream that takes the slow path, 2 s bound.
- **#23 zlib.rs:272:19 — `*= -> /=` in zexpand** (K). Loops because `limit /= 1` never grows, so the expansion loop spins. Kill test: `OP_ZLIB` with a small initial size on a stream needing expansion, 2 s bound.
- **#24 zlib.rs:419:15 — `+= -> *=` in parse_uncompressed_block** (K). Loops because the output index never advances, so stored-block parsing spins. Kill test: a stored-block zlib stream, 2 s bound.

## Counts and cross-reference

- K: **24**. E: **0**. Unconfirmed: **0**. No equivalent is claimed, so the A6 wrong-call rate does not apply to this set.
- **0 carry-overs**: none of the 24 appears in `mutants_run_a6f/mutants.out/missed.txt`. All 24 are new; 22 are in files A6 never mutated (`ctx.rs`, `png.rs`, `zlib.rs`), and the `info.rs` families are new entries even though that file was in A6's scope.
- The A6f survivors (41 misses in jpeg.rs/info.rs) do not reappear: with A6f's vectors in the suite they are all caught in A8. That is the hardening working.
