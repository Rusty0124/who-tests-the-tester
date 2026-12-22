# False-stable scan: run 1 nondeterminism vs aborted run 2 "ok"

**Question.** T4 established that B01_synthetic/015_return_stack_buffer bad.json was nondeterministic in
both invocations, so its run-2 `ok / flagged_and_tagged` was a lucky stable pair, not a behaviour change.
The follow-up question: is 015 a one-off, or the first case of a population where run-1 instability is
silently converted into a stable-looking run-2 record?

**Method.** `false_stable_scan.py`, read-only over the two committed raw files:
- run 1: `raw_37960ee08a7c644ee66e29855eca33903f702e67.jsonl` (1,168 records)
- aborted run 2: `raw2_37960ee08a7c644ee66e29855eca33903f702e67_ABORTED_015_stop.jsonl` (1,205 records)

A vector is a false-stable candidate when run 1 recorded `nondeterministic` for it and the aborted run 2
recorded `status: ok` — run 2's A1/A2 and B1/B2 pairs both agreed even though run 1's had not. No harness
code, no binaries and no measurements are touched.

**Result.** 34 vectors were nondeterministic in run 1. All 34 were reached by the aborted run 2.
- 33 recorded `nondeterministic` again in run 2.
- 1 recorded `ok`: B01_synthetic/015_return_stack_buffer bad.json, run 2 bucket `flagged_and_tagged`,
  with run 1 stdout lengths [17, 17, 7, 1] and run 2 lengths [17, 17, 1, 1].

That single vector is also the only STOP entry in `run2_ABORTED_015_stop.out`
(`kind: primary_bucket`, `old: nondeterministic`, `new: flagged_and_tagged`).

**Reading.** Within the coverage of the aborted run, 015 is the only case where run-1 instability collapsed
into a stable-looking run-2 pair. It is an isolated sampling artifact, not a systematic population, so the
comparison rule does not need changing; appending 015 to the UNSTABLE set (T4) is the minimal fix.

**Caveats.**
- Coverage is the aborted run's 1,205 records only. Every run-2 record here is one pass of two runs per
  variant, so a `stable` verdict is a lower bound: any genuinely nondeterministic case can match twice by
  luck, exactly as 015 did.
- The scan can only test vectors run 1 flagged as nondeterministic. The 1,134 vectors run 1 saw as stable
  cannot be checked this way; for the run-1 signal vectors, the T1 20-run-per-variant sibling scan is the
  only wider sample (`sibling_signal_scan.jsonl`).

**Evidence.** `evidence/tractor/false_stable_scan.jsonl` (34 rows plus a summary row),
`evidence/tractor/false_stable_scan.py`.
