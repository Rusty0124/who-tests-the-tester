# test09_overflow_int2 is unstable

B01_synthetic/009_stack_buffer_overflow/test_vectors/test09_overflow_int2.json is a known
segfault vector (has_ub: "This test should segfault"). It does not produce a stable exit
signal: in this 80-run sample, 11 returned rc -7 (SIGBUS) and 69 returned rc -11 (SIGSEGV).

The instability appears under both invocation modes and both builds:

- zero, absolute-path argv[0]: 18 x -11, 2 x -7
- zero, ./driver: 16 x -11, 4 x -7
- pattern, absolute-path argv[0]: 16 x -11, 4 x -7
- pattern, ./driver: 19 x -11, 1 x -7

stdout was empty in every run; stderr hashes were stable. Per-run data is in
evidence/tractor/test09_runs.jsonl; the script is evidence/tractor/test09_diagnose.py.

A previous 80-run sample of the same vector gave 19 x rc -7 and 61 x rc -11; the signal
varies between samples. The committed per-run file is the evidence for this sample.
