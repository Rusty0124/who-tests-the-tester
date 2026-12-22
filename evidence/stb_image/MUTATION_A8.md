# A8: full-core mutation at the frozen commit (2026-10-18)

> **INVALID — do not quote numbers from this file.** Run 6 is a failed run: the harness in the scratch tree compared nothing (2,473 of 2,725 logs failed with `only 0 … comparisons`, median test time 0.5 s, and the baseline never ran the harness). Root cause and reproduction: `MUTATION_A8_INVALID.md`. The numbers below are kept only as the record of that failed run. `readme_gen.py` and `report.py` do not reference this file (checked 2026-10-19), so no published figure is generated from it.

Pre-registered in `BENCHMARK.md` amendment **A8**. Command as registered in `docs/A8_RUNBOOK.md` run 6: `cargo mutants -p stb_image-core --test-package stb_image-harness --test-package stb_image-core --profile fastcheck -j 2 --timeout-multiplier 6 --minimum-test-timeout 730 --build-timeout 900` with a disk-backed `TMPDIR`; `MEASUREMENT_LOCK` on for the whole window. Log: `evidence/stb_image/mutants_a8.log`; raw verdicts: `evidence/stb_image/mutants_run_a8/mutants.out/`.

## Result (every number below is printed by `tools/a8_score.py`)

```
A8 full-core mutation: 2725 mutants = 2500 caught + 0 missed + 24 timeouts + 201 unviable
testable = 2524 (unviable excluded); ICE among unviable = 0
hangs_caught     2524/2524 = 100.00 %
hangs_excluded   2500/2500 = 100.00 %
hangs_missed     2500/2524 = 99.05 %
equivalents claimed: 0 -> equivalents-out variant equals the raw treatments
hardened run; blind reference 91.93 % (read from MUTATION_A6d.md, not recomputed)
A6 equivalent claims: 10 of 30 disproven = 33.33 % wrong-call rate
```

**Treatments, named:** raw with hangs counted as caught 100.00 % (2,524/2,524); with hangs excluded 100.00 % (2,500/2,500); with hangs counted as missed **99.05 %** (2,500/2,524). **Equivalents out:** A8 claims no equivalents, so that variant is identical to the raw treatments — there is nothing to remove. **Blind versus hardened:** this is a **hardened** run (A6f's vectors, A10's zero heap-and-stack oracle, A12's loader channel); the blind reference is **91.93 %** at the pre-A6f revision, and it is read from `MUTATION_A6d.md` rather than recomputed, because recomputing it would need the pre-hardening suite.

## Triage: 0 missed, 24 timeouts, all class K

`missed.txt` is empty. The 24 timeouts are all **hangs** and every one is **K**; full per-mutant rows with the input and the proposed kill test are in `proposals/A8_VECTORS.md`. None is equivalent (a hang is observable), and none is unconfirmed.

**The structural cause, one line:** H1's per-case limit arms only for JPEG-starting inputs, so a hang in PNG, HDR, PNM, zlib or the context reader is bounded only by the per-mutant 730 s budget. One harness change — arm the per-case limit (or a watchdog) for every op — turns all 24 into bounded failures. Proposed, not applied: A8 publishes gaps as open.

**Carry-over:** **0**. None of the 24 appears in `mutants_run_a6f/mutants.out/missed.txt`; 22 are in files A6 never mutated (`ctx.rs`, `png.rs`, `zlib.rs`). Conversely the 41 A6f survivors do not reappear at all — A6f's vectors are in this suite and every one of them is now caught.

## Unviable: 201, none of them ICE

`grep` for `compiler unexpectedly panicked` across the run's 201 unviable logs finds **0**. They are genuinely non-compiling mutants (the sample is type errors: `Res::new()` and `Default::default()` against concrete signatures), so they are excluded from the denominator under A8's rule. No infrastructure failure occurred in this run.

## What this supports and what it does not

* Supports: at the frozen commit, with the hardened suite, the full core reaches 100.00 % on the two hanging-caught treatments and 99.05 % if hangs count as misses. The A6f hardening is what produces that, so the pair blind 91.93 % / hardened 100.00 % should always be quoted together.
* Does not support: any statement that the suite catches everything a hung case could show. The 24 hangs are caught only by the global budget, and 24 mutants are exactly the ones a bounded per-op watchdog would catch on the merits.
* The equivalent wrong-call rate (10 of 30, 33.33 %) is quoted so that any future E claim in this family carries it; A8 makes no E claims, so it does not affect these numbers.
