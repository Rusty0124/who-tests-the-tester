# Run 2 supersedes run 1 auxiliary counts

Run 1 stays published as run 1. Run 2 uses the T1 driver naming; its auxiliary counts (stderr_only,
match_a, match_b) supersede run 1. Primary counts are recomputed from `raw2_37960ee08a7c644ee66e29855eca33903f702e67.jsonl`
by `tools/tractor/recompute2.py`, which derives every bucket from status/flag/tagged and ignores the stored
bucket field. See summary2.json / summary2.md for the harness's own counts.

## Amendments and what each changed

- **T1** (approved 2026-10-24): build each variant as `driver` in separate directories and invoke it as
  `./driver` in a fresh cwd, with no argv[0] normalisation. Removes the harness artifact that made
  B01_synthetic/007_errno_pow test10 disagree through its printed argv[0].
- **T2** (approved 2026-10-24): scope. Run 1 executed 53 cases / 1,168 vectors of the corpus's 127 cases /
  1,528 vectors. Four non-_lib cases joined the rerun — container_of and macrodepth_add_5,
  macrodepth_mul_4, macrodepth_sub_6, built with the documented OP/REPEAT values — adding 37 vectors.
  The 69 _lib cases stay out (no executable target, library-state vectors), and 008_long_run stays selected
  but contributes no vector. Run-2 totals: 57 cases / 1,205 vectors.
- **T3** (approved 2026-10-24): two vectors declared known-unstable and excluded from the primary-change
  stop check — B01_synthetic/009_stack_buffer_overflow test09_overflow_int2.json (crash signal flips
  between -11 and -7) and B02_synthetic/strcpy 61.json (20 distinct outcomes in the pattern variant).
- **T4** (approved 2026-10-25 01:36): B01_synthetic/015_return_stack_buffer bad.json declared known-unstable
  after the 80-run scan showed nondeterminism under both invocations, so its run-2 `ok` in the aborted
  attempt was a lucky stable pair rather than a T1 effect.

## Aborted run-2 attempts

- `raw2_37960ee08a7c644ee66e29855eca33903f702e67_ABORTED_include_bug.jsonl` — builds omitted
  test_case/include. Kept as evidence; not used for counts.
- `raw2_37960ee08a7c644ee66e29855eca33903f702e67_ABORTED_015_stop.jsonl` together with
  `run2_ABORTED_015_stop.out` — the run stopped on a primary bucket change at
  015_return_stack_buffer bad.json (nondeterministic -> flagged_and_tagged) before 015 was declared
  unstable. Kept as evidence; not used for counts.

## UNSTABLE vectors (excluded from the primary-change stop check)

1. B01_synthetic/009_stack_buffer_overflow — test_vectors/test09_overflow_int2.json
2. B02_synthetic/strcpy — test_vectors/61.json
3. B01_synthetic/015_return_stack_buffer — test_vectors/bad.json

## False-stable scan

`false_stable_scan.py` compared run 1's nondeterministic vectors against the aborted run 2's records:
34 vectors were nondeterministic in run 1 and all 34 were reached by that run. 33 came back
nondeterministic again; exactly one — 015_return_stack_buffer bad.json — came back `ok`, the false-stable
case that became T4. Evidence: `false_stable_scan.jsonl` (34 rows plus a summary row),
`FALSE_STABLE_SCAN.md`. With one pass of two runs per variant this is a lower bound, not a census.

## Old vs new counts, as printed by recompute2.py --with-run1

```
{
 "old": {
  "raw": "raw_37960ee08a7c644ee66e29855eca33903f702e67.jsonl",
  "records": 1168,
  "cases": 53,
  "primary": {
   "flagged_and_tagged": 5,
   "flagged_not_tagged": 0,
   "tagged_not_flagged": 42,
   "neither": 1087
  },
  "nondeterministic": 34,
  "stderr_only": 1,
  "other_statuses": {},
  "totals": {
   "cases": 53,
   "vectors": 1168
  }
 },
 "new": {
  "raw": "raw2_37960ee08a7c644ee66e29855eca33903f702e67.jsonl",
  "records": 1205,
  "cases": 57,
  "primary": {
   "flagged_and_tagged": 5,
   "flagged_not_tagged": 0,
   "tagged_not_flagged": 42,
   "neither": 1123
  },
  "nondeterministic": 35,
  "stderr_only": 0,
  "other_statuses": {},
  "totals": {
   "cases": 57,
   "vectors": 1205
  }
 }
}
```

neither grows by 36, the macrodepth vectors. tagged_not_flagged stays at 42 because container_of test0 joins it (+1) and 009 test09_overflow_int2 leaves it for nondeterministic (-1); nondeterministic grows by that one vector, 34 to 35. stderr_only falls to 0 because 007_errno_pow test10 is no longer a stderr-only divergence under the T1 invocation.
