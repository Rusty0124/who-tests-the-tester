# MUTATION_A3_TRIAGE.md: reading the 73 surviving mutants (written 2026-10-11)

Source: `evidence/stb_image/MUTATION_REPORT_A3.md` (A3 result: 1,212 mutants, 1,025 caught, 73 missed, 15 timeouts, 99 unviable).

**Method and limits.** I read the source around every surviving mutant. The classes below are my judgement from reading the code. I did not run anything to prove a mutant equivalent, and counts are hand counts (give or take 2). "Capacity-only" means the mutation changes how much memory is reserved, and later code (`push`, `resize`) fixes the length, so the output is unchanged. Such a mutant could be killed only by measuring memory, which is not what the tests are for.

## Summary

| class | meaning | approx. count |
|---|---|---|
| K | Real gap, cheap to kill with an ordinary test | 9 |
| G | Guard that needs a huge or hostile input (allocation failure, size overflow, > 2 GB output) | 7 |
| D | Defensive code not reachable through the public API | 6 |
| C | Capacity-only (output-invisible) | 32 |
| E | Equivalent or boundary-equivalent | 18 |

About 9 of 73 are real, cheaply testable gaps. If all nine were killed the score would be (1,025 + 9) / 1,098 = 94.2 % (timeouts excluded). The class counts add up to about 72 because I counted by hand; treat each as approximate.

## K: real gaps, cheap to kill

| mutant | what it means | test that would kill it |
|---|---|---|
| zlib.rs:264:18 `==`→`!=` | The deliberate hang fix (`if limit == 0 { limit = 1 }`) has no test. | Decode a zlib stream with `initial_size == 0` through `zlib_decode_malloc_guesssize`; expect the right bytes. The C hangs on this input, so the oracle is Python's `zlib.decompress`, not the C. |
| zlib.rs:63:25 `!=`→`==` | Oversubscribed code lengths are not rejected ("bad codelengths"). | A dynamic-Huffman stream with oversubscribed lengths; C and Rust must both fail. |
| zlib.rs:184:20 `return -1`→`1` | Out-of-range symbol index returns a wrong symbol instead of an error. | A stream that makes `b` fall outside `0..ZNSYMS`; C and Rust must agree. |
| zlib.rs:188:20 `return -1`→`1` | Code-size mismatch (incomplete code) returns a wrong symbol. | A stream with an incomplete code that decodes to a code of the wrong size. |
| convert.rs:129:37 `\|\|`→`&&` | Invalid `req_comp` or `img_n` is rejected only if both are invalid. | `req_comp` outside 1..4 with a valid image; expect "unsupported". (C asserts here; the Rust fails cleanly. This is the pre-registered deliberate fix.) |
| convert.rs:46:10, 46:14, 46:19 | `addints_valid` boundary conditions. | Boundary inputs in the existing C-vs-Rust internal-op differential (`harness/src/subject.rs`, op 5): a == i32::MIN - b, a == i32::MAX - b, mixed signs. |
| convert.rs:62:10 | `mul2shorts_valid` boundary. | Same, op 6: a == i16::MAX / b and a == i16::MIN / b, b = -1, 0, 1. |

Correction to an earlier note of mine: `ctx.rs:241` (`Ctx::skip`, `n < 0`→`n <= 0`) is **not** a real gap. `n == 0` already returns two lines above, so the mutant behaves identically.

## G: needs a huge or hostile input

* png.rs:100:22 and three variants of png.rs:100:38: the `outofmem` return when the allocation fails. Needs a header that passes the size check but exceeds available memory; result depends on the machine.
* png.rs:266:27: output-byte overflow check for interlaced images; needs crafted dimensions.
* zlib.rs:261:27 `<`→`==` and zlib.rs:269:22 `>`→`==`: overflow guards that trigger only past 2 to 4 GB of inflated output. Not practical to test.

## D: not reachable through the public API

convert.rs:240:14 (`b + row_len` bound in `vertical_flip`), convert.rs:78:14 (two variants; `malloc_sized` with zero or negative size, where negative sizes fail anyway), png.rs:337:18 (dead branch, commented as unreachable), zlib.rs:406:18 and zlib.rs:413:23 (header drain in `parse_uncompressed_block`). Unit tests calling the internal functions directly would kill some of these; that would not say anything about decoder behaviour.

## C: capacity-only (32)

Mutations in memory sizing whose result is overwritten by later `push` or `resize`: convert.rs 82:35 (x2), 78:5, 140:29, 253:56 (x2), 253:71 (x2), 279:55 (x2), 279:70 (x2); ctx.rs:264:38; png.rs 90:36 (x2), 90:51 (x2), 94:18, 122:62 (x2), 284:28 (x2), 394:58 (x2), 656:36, 658:51 (x3), 660:43 (x2); zlib.rs 268:37, 272:19.

## E: equivalent or boundary-equivalent (18)

convert.rs 286:22 and 287:22 (clamp at exactly 0 and 255 gives the same value); ctx.rs 241:14 and 248:21; png.rs 30:19 and 31:19 (Paeth ties give the same min/max); png.rs 139:61 (swapping the two filter rows is symmetric because both start zeroed); png.rs 227:55 (`|`→`^` on disjoint bits); zlib.rs 75:39 (disjoint bits); zlib.rs 175:32 (x2), 348:38 (x2), 348:43 (array padding only grows or leaves a different but sufficient size); zlib.rs 381:25 (later `n != ntot` check gives the same error); zlib.rs 400:23 (discarding zero bits); zlib.rs 261:27 and 269:22 (`<=`, `>=` boundary variants); lib.rs:194:5 (keep-alive function).

## What this means for the claim

The 93.4 % score is not hiding a broken decoder: of 73 survivors, about 9 point at untested but real behaviour (mostly corrupt-input handling in zlib and argument validation), and most of the rest cannot change the output. It still means the test suite does not check that corrupt Huffman streams are rejected the same way as the C, or that the zlib hang fix works.
