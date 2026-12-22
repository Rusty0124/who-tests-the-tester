# B01_synthetic/007_errno_pow, test10: harness argv[0] artifact

Date: 2026-10-24. Read-only investigation of the one stderr-only difference in
evidence/tractor/raw_37960ee08a7c644ee66e29855eca33903f702e67.jsonl.

## Result

The difference is a harness bug: the two builds were written as differently named binaries
(B01_synthetic_007_errno_pow_a and B01_synthetic_007_errno_pow_b), and this vector prints
argv[0]. It is not a libm difference and not uninitialised memory.

## Vector, verbatim

    {
      "rc": 1,
      "argv": [
        "2",
        "3",
        "extra"
      ],
      "stderr": {
        "pattern": "^Usage: .*/driver base exponent\n$",
        "is_regex": true
      }
    }

## A vs B (exact bytes)

    $ env -i PATH=/usr/bin:/bin TZ=UTC LANG=C LC_ALL=C HOME=/tmp/tr007/home LD_PRELOAD=/tmp/tr007/libtractorheap.so TRACTOR_FILL=zero /tmp/tr007/a/B01_synthetic_007_errno_pow_a 2 3 extra
    Usage: /tmp/tr007/a/B01_synthetic_007_errno_pow_a base exponent
    rc=1

    $ env -i PATH=/usr/bin:/bin TZ=UTC LANG=C LC_ALL=C HOME=/tmp/tr007/home LD_PRELOAD=/tmp/tr007/libtractorheap.so TRACTOR_FILL=pattern /tmp/tr007/b/B01_synthetic_007_errno_pow_b 2 3 extra
    Usage: /tmp/tr007/b/B01_synthetic_007_errno_pow_b base exponent
    rc=1

    $ diff -u /tmp/tr007/a.err /tmp/tr007/b.err
    --- /tmp/tr007/a.err
    +++ /tmp/tr007/b.err
    @@ -1 +1 @@
    -Usage: /tmp/tr007/a/B01_synthetic_007_errno_pow_a base exponent
    +Usage: /tmp/tr007/b/B01_synthetic_007_errno_pow_b base exponent

Both stdout files are 0 bytes. Only the argv[0] substring differs.

## Expected vs actual

    A stderr repr: 'Usage: /tmp/tr007/a/B01_synthetic_007_errno_pow_a base exponent\n'
    A regex match: False
    B stderr repr: 'Usage: /tmp/tr007/b/B01_synthetic_007_errno_pow_b base exponent\n'
    B regex match: False

The expected regex requires the path to end in /driver; ours ends in _a or _b. rc=1 matches,
stdout is empty and the vector has no stdout field.

## Source, verbatim

    10  int main(int argc, char *argv[]) {
    11      if (argc != 3) {
    12          fprintf(stderr, "Usage: %s base exponent\n", argv[0]);
    13          return 1;
    14      }
    ...
    41      errno = 0;
    42      double result = pow(base, exponent);

test10 has three vector arguments plus the program name, so argc == 4; line 12 prints argv[0]
and returns before strtod or pow. The libm path is never reached.

## Proof that the name is the cause

    $ cat /tmp/tractor-corpus/Public-Tests/B01_synthetic/007_errno_pow/test_case/CMakeLists.txt
    # © 2026 Massachusetts Institute of Technology
    # MIT License
    cmake_minimum_required(VERSION 3.10)
    project(errno-pow)
    add_executable(driver
        src/main.c)
    target_link_libraries(driver m)

    $ cp /tmp/tr007/a/B01_synthetic_007_errno_pow_a /tmp/tr007/run/driver
    $ env -i PATH=/usr/bin:/bin TZ=UTC LANG=C LC_ALL=C HOME=/tmp/tr007/home LD_PRELOAD=/tmp/tr007/libtractorheap.so TRACTOR_FILL=zero /tmp/tr007/run/driver 2 3 extra
    Usage: /tmp/tr007/run/driver base exponent
    rc=1

    $ cp /tmp/tr007/b/B01_synthetic_007_errno_pow_b /tmp/tr007/run/driver
    $ env -i PATH=/usr/bin:/bin TZ=UTC LANG=C LC_ALL=C HOME=/tmp/tr007/home LD_PRELOAD=/tmp/tr007/libtractorheap.so TRACTOR_FILL=pattern /tmp/tr007/run/driver 2 3 extra
    Usage: /tmp/tr007/run/driver base exponent
    rc=1

    $ diff -u /tmp/tr007/da.err /tmp/tr007/db.err
    (no output; stderr identical)
    da regex match: True
    db regex match: True

Both builds produce identical stderr and match the expected output once argv[0] is the same.
The corpus runner builds a target named driver; this harness names binaries per case and variant.

## Classification impact

Cause class: (c) harness/comparison bug. With a fixed harness name, this vector's stderr-only
difference becomes 0 and its expected output matches under both builds. The four primary counts
are unchanged (it was neither flagged nor tagged for a flag). No count or BENCHMARK.md text was
changed by this note.

## Build commands, verbatim

    clang -shared -fPIC -O2 -o /tmp/tr007/libtractorheap.so <repo root>/tools/tractor/heap_shim.c -ldl
    clang -O1 -g -fno-omit-frame-pointer -ftrivial-auto-var-init=zero -I /tmp/tractor-corpus/Public-Tests/B01_synthetic/007_errno_pow/test_case/src /tmp/tractor-corpus/Public-Tests/B01_synthetic/007_errno_pow/test_case/src/main.c -o /tmp/tr007/a/B01_synthetic_007_errno_pow_a -lm
    clang -O1 -g -fno-omit-frame-pointer -ftrivial-auto-var-init=pattern -I /tmp/tractor-corpus/Public-Tests/B01_synthetic/007_errno_pow/test_case/src /tmp/tractor-corpus/Public-Tests/B01_synthetic/007_errno_pow/test_case/src/main.c -o /tmp/tr007/b/B01_synthetic_007_errno_pow_b -lm
