# A6f triage: the mutant checks (each kill vector applied and run)

TRIAGE_A6C.md and TRIAGE_A6D_JPEG.md only *predicted* mutant behaviour; this triage ran it.  For every mutant
this triage claims is killed, the exact cargo-mutants token change was applied to a **scratch copy** of
`core/src` (never to the repo), the probe was rebuilt, and the vectors were re-run.  Raw log:
`a6f_mutants_log.txt`; scripts: `a6f_mutant_check.sh` (driver) + `mutate.py` handling, and the probe is
`a6f_rust_probe.rs`.

Method: `~/.cache/triage21/` contains `core_pristine/` (a copy of `targets/stb_image/core`) and
`rustprobe/` (a no-dependency crate whose only dependency is a path to the copy, so the probe links a
*freshly built* library; a failed build aborts the sweep, so no stale binary is ever run).  The probe calls
`detect`, `info`, `is_16bit`, `is_hdr` and `load_u8` in memory mode and prints the same fields the C
oracle prints.  Release profile with `overflow-checks = true` mirrors the mutation profile (`fastcheck`).

| mutant (cargo-mutants description) | vector that separates it from the C | observed |
|---|---|---|
| info.rs:427:39 replace - with + in hdr_gettoken | H08 | x 1 -> 16 |
| info.rs:427:39 replace - with / in hdr_gettoken | H08 | x 1 -> 16 |
| info.rs:455:67 replace + with * in strtol10 | H07 | y 0 -> 1 |
| info.rs:536:18 replace > with == in pnm_getinteger | N01 (ret 1 -> 0), N02 (ret 0 -> 1, x -> 214748365), N04 (x=3,y=2,ret 1) | divergence |
| info.rs:536:18 replace > with >= in pnm_getinteger | N01 | ret 1 -> 0 |
| info.rs:536:30 replace `\|\|` with && in pnm_getinteger | N02 (x -> 214748365), N04 (x -> 2147483647), N03 (**panic**) | divergence |
| info.rs:536:67 replace > with == in pnm_getinteger | N04 (ret 0 -> 1, x -> 3, y -> 2), N03 (**panic**) | divergence |
| info.rs:536:67 replace > with < in pnm_getinteger | N01 (ret 1 -> 0), N03 (**panic**) | divergence |
| info.rs:536:67 replace > with >= in pnm_getinteger | N04 (ret 0 -> 1, x -> 3, y -> 2) | divergence |
| jpeg.rs:571:21 replace > with >= in Jpeg::huff_decode | J02 | load_ret 1 -> 0 |
| jpeg.rs:572:20 delete - in Jpeg::huff_decode | none - J00/J02/J03 identical, load_reason identical | **not killed; E** |

The panic (N03) is reported by the probe as exit code 101 at `core/src/info.rs:533` ("attempt to multiply with
overflow"), i.e. inside pnm_getinteger's `value * 10` - the harness records a subject panic as a divergence
(compare.rs / the rust_panic assertion in diff_smoke.rs), which is what kills 445:11 in A6c.

`jpeg.rs:572:20` deserves its own note: A6d predicted it would be killed by the "code not found" (k == 17)
input.  The line is not that return.  In the C it is

    if (k == 17) { j->code_bits -= 16; return -1; }   /* the code-not-found branch */
    if (k > j->code_bits) return -1;                  /* <- this is jpeg.rs:572 */

and the second guard is unreachable: every one of the five huff_decode call sites is immediately preceded by
`if code_bits < 16 { grow_buffer() }`, so at the k test either code_bits > 24 (grow_buffer loops until it
exceeds 24) or the grow already hit the end marker and set nomore, in which case huff_decode's own
`if code_bits < 16` top-up pads with zero bytes to the same > 24.  k is at most 17, and k == 17 is handled by
the previous branch, so k <= code_bits always.  The measurement agrees: J03 (k == 17) and the
single-zero-byte variant (k == 16 with 8 valid bits, which the zero padding turns into 32) decode exactly as
the C does, with the same failure reason.

## Limitations

* The mutant checked is the cargo-mutants token change applied by hand, not a `cargo mutants` run (the lock and
  the instruction forbid that).  Both are the same edit; the hand check buys the per-vector evidence that a
  cargo-mutants run only reports as caught/missed.
* Only memory mode was exercised by the probe.  The callback modes matter for one class (stream position, i.e.
  src_pos) - see the note in TRIAGE_A6F.md about 536:67.
* The E/G/C arguments for the rows this triage does *not* claim to kill are code-reading arguments, as in A6c
  and A6d; they are listed in TRIAGE_A6F.md with the reasoning the reviewer can check.
