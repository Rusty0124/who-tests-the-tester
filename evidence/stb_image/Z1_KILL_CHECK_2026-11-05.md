# A8B-Z1 kill check — 2026-11-05

**Mutant:** `targets/stb_image/core/src/zlib.rs:63:25: replace != with == in ZHuffman::build`
**Vector:** A8B-Z1, `evidence/stb_image/proposals/A8B_VECTORS.md`
**Mode:** diagnostic only; scratch copy at `~/.cache/verimun-z1`; no scored run, no mutation counts changed.

## Input

6 bytes, hex:

    78 01 05 00 12 01

Construction (DEFLATE bit order, LSB-first except Huffman codes):

- `78 01`: zlib header, CM=8, CINFO=7, FCHECK valid (0x7801 % 31 == 0).
- `05 00 12 01`: one final dynamic-Huffman block.
  - BFINAL=1, BTYPE=10.
  - HLIT=0 (257 literal/length codes), HDIST=0 (1 distance code), HCLEN=0 (4 code-length code lengths).
  - The four code-length code lengths are, in the header order 16,17,18,0: `1, 1, 2, 0`.
    This makes `sizes[1] = 2` and `sizes[2] = 1`.
  - The per-length check passes (2 <= 2, 1 <= 4), but the cumulative code check fails at i=2:
    after i=1, code = 2 and shifts to 4; at i=2, code = 4 + 1 = 5 > 4, so
    `ZHuffman::build` returns `bad codelengths`.
- The stream ends there; the decoder rejects before it needs the rest of the block.

This is a hand-built dynamic-header prefix, not a complete deflate stream. It is enough to reach
`ZHuffman::build` for the code-length table.

## Commands

Scratch copy (outside the repo):

    rsync -a --exclude .git --exclude target --exclude evidence --exclude build \
      <repo root>/ ~/.cache/verimun-z1/
    cd ~/.cache/verimun-z1

C oracle, from the upstream header:

    clang -O1 -I targets/stb_image/upstream z1.c -lm -o z1_c
    ./z1_c z1.bin

Rust core (example added only under the scratch copy):

    CARGO_NET_OFFLINE=true cargo run --profile fastcheck -p stb_image-core \
      --example z1check -- z1.bin

Mutation (scratch only; `/tmp/zlib.orig.rs` kept for revert):

    perl -0pi -e 's/if sizes\[i\] != 0 && code > \(1 << i\)/if sizes[i] == 0 && code > (1 << i)/' \
      targets/stb_image/core/src/zlib.rs
    CARGO_NET_OFFLINE=true cargo run --profile fastcheck -p stb_image-core \
      --example z1check -- z1.bin

Positive control (a caught mutant from `mutants_run_a8b/mutants.out/caught.txt`,
`zlib.rs:52:19: replace > with ==`):

    perl -0pi -e 's/if sz > \(1 << i\)/if sz == (1 << i)/' \
      targets/stb_image/core/src/zlib.rs
    CARGO_NET_OFFLINE=true cargo run --profile fastcheck -p stb_image-core \
      --example z1check -- z1.bin

## Raw output

a. C oracle (`stbi_zlib_decode_buffer`, 1024-byte output buffer):

    buffer_result=-1 reason=bad codelengths

b. Unmutated Rust core:

    buffer_result=fail len=0 reason=Some(Msg("bad codelengths"))

c. Rust core with ONLY `!= -> ==` at `zlib.rs:63:25`:

    buffer_result=fail len=0 reason=Some(Msg("bad codelengths"))

The mutant's result is identical in success flag, byte count and failure reason. **c does not differ.**

Reach check (diagnostic only): changing line 64's message to `z1-line63` in the scratch copy made
the unmutated run print `reason=Some(Msg("z1-line63"))`, so this input does reach the target
check; the mutant then fails later, at another `bad codelengths` check.

Positive control output:

    unmutated: buffer_result=fail len=0 reason=Some(Msg("bad codelengths"))
    52 > -> ==: buffer_result=fail len=0 reason=Some(Msg("bad sizes"))

The method detects that mutation (different reason), so the negative result above is not a harness
or build artifact.

## Verdict

**NOT KILLED.** A8B-Z1 as specified does not kill the missed mutant: the observable result
(`NULL`/failure, zero bytes, reason `bad codelengths`) is the same with and without the mutation.
The input reaches `ZHuffman::build` and the mutant skips line 63, but it fails later with the same
reason, so it cannot be used as a discriminating test. Per the proposal's own rule, a vector that
cannot be shown to kill is not a kill vector.

A working vector would need the mutant to **accept** the over-subscribed table and complete
(or fail with a different reason/output). That requires a valid post-header payload encoded under
the over-subscribed table; that was not established here.

## Files

- New: this file.
- Operator log: `docs/OPERATOR_LOG.md` (instruction logged before the work, commit `06243db`).
- No other file changed; the scratch copy is outside the repository.
