# JPEG 1M rerun against the stated equivalence target - A4 (2026-10-12)

Stamp: `evidence/stb_image/jpeg_gen1m_a4.stamp.txt`
- commit: `6267924845e144b612526dc0b9ebc45d8c3e8ef8`
- date: 2026-10-12T23:16:51-04:00
- oracle: `worker_release_nosimd`
- oracle flags: `clang -O2 -fwrapv -DSTBI_NO_SIMD -DSTBI_MALLOC(sz)=calloc(1,(sz))` (zero-initialised heap)
- command: `SB_ORACLE=release_nosimd sbdiff genjpeg --cases 1000000 --seed 777 --threads 4 --label jpeg_gen1m_a4`
- raw result: `evidence/stb_image/jpeg_gen1m_a4.jsonl`

## Result (1,000,008 cases total; 250.8 s)

| family | cases | compared | unsupported | divergences | Rust panics |
|---|---|---|---|---|---|
| jpeg | 990,203 | 990,181 | 22 | **0** | **0** |
| unknown | 9,804 | 2,915 | 6,889 | 0 | 0 |
| ? | 1 | 0 | 0 | 0 | 0 |

- Quirk counter `cb_prefix_took_untranslated_loader` = 22 (counted, not compared, per A4).
- The 1 `?` case: the C aborted (assert in `stbi__convert_format`, `req_comp=9`); Rust was clean ("not translated").

## What this measures that the 2026-10-09 run did not

- Under A5 the scalar reference is the fwrapv build, so inputs that abort under ASan/UBSan on signed-overflow UB are now compared; the 2026-10-09 run (`jpeg_gen1m.jsonl`) excluded 14,858 such cases. Divergences are still 0.
- Consequence, accepted in A5: the UB counters are zero in this run. UB counts remain documented from `jpeg_gen1m.jsonl` (14,858 C aborts; 14,857 signed-overflow UBSan hits).

## Not met (stated plainly)

- The **jpeg family** generated count is 990,203, below the pre-registered 1,000,000 per-family threshold (the run total, 1,000,008, includes the unknown-family and quirk cases). A future run must raise the per-family count.
- The C aborts (assert) on 1 of 1,000,008 generated cases; Rust returns "not translated" there.

## Status

0 divergences, 0 panics against the stated target build. Criterion 3's per-family 1,000,000 count is still not met.
