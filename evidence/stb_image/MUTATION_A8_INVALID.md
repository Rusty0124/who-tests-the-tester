# MUTATION_A8_INVALID — run 6 is a failed run, not a pass (2026-10-19)

**Verdict: INVALID.** The numbers in `mutants_run_a8` measure a harness that compared almost nothing; they are not a mutation score and must not be quoted as one.

## Evidence

* **2,473 of 2,725 per-mutant logs** contain a `only 0 … comparisons` failure. The internal-op tests report **0 in all 2,473** (`helpers: 0`, `convert: 0`, `hdr: 0`, `zlib: 0`, `dims: 2`), and the corpus/header/gen counts are a fraction of the expected ones (`corpus: 6106` vs a >= 20,000 floor, `headers: 2370` vs 14,000, `genjpeg: 237`).
* **Median per-mutant test time 0.5 s**; the whole run took 3 h 45 m. A working suite is ~250 s per mutant, so nothing was actually exercised.
* **All 41 A6f-missed mutants are recorded as `caught`**, including the ones triaged as suspected equivalents. A6f measured them as misses; a harness that catches all of them in half a second is not comparing.
* **The baseline never ran the harness.** `mutants.out/log/baseline.log` shows one package only - `cargo test --package=stb_image-core@0.1.0`, a single unit test (`png::tests::paeth_exhaustive`, 0.02 s) plus doc-tests. The suite that judges mutants is `diff_smoke`, and the baseline never touched it.

## Reproduction (exact, as instructed)

```
R=$HOME/.cache/verimun-a8-repro; rm -rf $R; mkdir -p $R
rsync -a --exclude target --exclude .git ~/overnight-rust-2-clone/ $R/
cd $R && cargo test --profile fastcheck -p stb_image-harness --test diff_smoke -- --nocapture
```

Result: **13 of 14 tests fail in 0.57 s** with the same messages: `corpus: only 6106 comparisons`, `convert: only 0`, `headers: only 2370`, `hdr: only 0`, `helpers: only 0`, `zlib: only 0`, `dims: only 2`, `genjpeg: only 237`. One genuine-looking divergence appears with **garbage C values** (`x c=-939524145 rust=-12345; comp c=16777167 rust=-12345`), which is the decoder reading misaligned bytes.

## Root cause: `emit_simple` never got the A12 byte

A12 added a `loader_family` byte to the **main** worker payload (`worker_core.h`, the block that emits `family` then `loader_family`). Internal ops (helper, ctx, convfmt, h2l, ldr) are emitted by a **separate** function, `emit_simple`, which still writes only `family`:

```
static void emit_simple(...) { ... hdr[h++] = family;   /* no loader_family byte */
main payload:            hdr[h++] = (uint8_t)family; hdr[h++] = (uint8_t)loader_family;
```

Every internal-op response is therefore **one byte short**, so `Outcome::decode` shifts by one byte: x/y/comp become garbage and the comparison skips the case. The corpus, header and gen counts fall because their request sets include internal-op cases. The 100k smoke after A12 passed because `gen` exercises only the main load path - which is exactly why this slipped through.

## Required fix (harness/oracle code - not applied under the freeze)

Add the missing byte in `emit_simple` (`hdr[h++] = 255;` after `family`, since internal ops have no loader), rebuild the workers and the harness, and re-run the pre-check below until the unmutated suite passes with real counts. **Because this touches the harness, the freeze commit must be re-recorded and runs 2-3 redone (a few minutes).** Applied only on the operator's word; no source change was made.

## Gates added (so this cannot pass again)

`tools/a8.sh run6` now, before the campaign: copies the tree to `$TMPDIR/precheck` and runs the unmutated `diff_smoke` suite there - STOP if it does not pass with real counts. After it: STOP if any log contains `only 0`, if the median per-mutant test time is below 60 s, or if any A6f-missed mutant appears in the run's `caught.txt`.
