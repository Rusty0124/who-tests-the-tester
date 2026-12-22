# A8B-Z1b kill check — distance table only — 2026-11-05

**Mutant:** `targets/stb_image/core/src/zlib.rs:63:25: replace != with == in ZHuffman::build`
**Vector:** Z1b (same proposal family as A8B-Z1, `evidence/stb_image/proposals/A8B_VECTORS.md`)
**Mode:** diagnostic only; scratch copy `~/.cache/verimun-z1b`; no scored run, no mutation counts changed.

**Hypothesis.** The line-63 mutant is observable if the over-subscribed table is never used: make the
**distance** table over-subscribed, keep the literal/length table valid, and encode only literals plus
end-of-block, so no distance code is ever decoded. The C rejects at build time; the mutant skips the
check, builds the unused table, and completes.

## Input

Committed input: `evidence/stb_image/Z1B_INPUT_2026-11-05.bin`
Size: 188 bytes
SHA-256: `31e9ade212a2c2b317b235fdf5724e26a1ad72c3efeec957d093453ecbd8754b`

Hex:

    780105f001a06ddbb66ddb0a218410420821841042082184104208218410420821841042082184104208218410420821841042082184104208218410420821841042082184104208218410420821841042082184104208218410420821841042082184104208218410420821841042082184104208218410420821841042082184104208218410420821841042082184104208218410420821841042082184104208218410420821841042080020449850c68554da58170000000001

Construction (DEFLATE bit order; Huffman codes MSB-first):

- `78 01`: zlib header, CM=8, CINFO=7, FCHECK valid.
- One final dynamic block (BFINAL=1, BTYPE=10).
- HLIT=0 → 257 literal/length codes; HDIST=16 → 17 distance codes; HCLEN=15 → 19 code-length
  code lengths.
- Code-length alphabet: symbols 1..15 each have length 5 (15 codes, capacity 32; valid).
- 257 literal/length code lengths, all 9 (257 codes, capacity 512; valid).
- 17 distance code lengths: `1,1,2,2,3,4,5,6,7,8,9,10,11,12,13,14,15`.
  `sizes[1]=2`, `sizes[2]=2`: the cumulative code count is 6 at i=2, above `1<<2 = 4`.
  The per-length check passes (2 <= 2, 2 <= 4), so the failure is `bad codelengths`, not
  `bad sizes`. Every length 3..15 also has a nonzero size, so the mutant's
  `sizes[i] == 0 && code > (1 << i)` check never fires.
- The data contains only the end-of-block symbol (literal/length symbol 256, code 256, 9 bits);
  the distance table is never used. Adler32 of the empty output follows: `00 00 00 01`.

## Commands

    rsync -a --exclude .git --exclude target --exclude evidence --exclude build \
      <repo root>/ ~/.cache/verimun-z1b/
    cd ~/.cache/verimun-z1b

C oracle:

    clang -O1 -I targets/stb_image/upstream z1b.c -lm -o z1b_c
    ./z1b_c z1b_dist.bin

Rust core (example added only in the scratch copy):

    CARGO_NET_OFFLINE=true cargo run --profile fastcheck -p stb_image-core \
      --example z1bcheck -- z1b_dist.bin

Mutation (scratch only):

    perl -0pi -e 's/if sizes\[i\] != 0 && code > \(1 << i\)/if sizes[i] == 0 && code > (1 << i)/' \
      targets/stb_image/core/src/zlib.rs
    CARGO_NET_OFFLINE=true cargo build --profile fastcheck -p stb_image-core --example z1bcheck
    ./target/fastcheck/examples/z1bcheck z1b_dist.bin

Positive control (caught mutant `zlib.rs:52:19: replace > with ==`):

    perl -0pi -e 's/if sz > \(1 << i\)/if sz == (1 << i)/' \
      targets/stb_image/core/src/zlib.rs
    CARGO_NET_OFFLINE=true cargo build --profile fastcheck -p stb_image-core --example z1bcheck
    ./target/fastcheck/examples/z1bcheck z1b_dist.bin

## Raw output

a. C oracle (`stbi_zlib_decode_buffer`, 1024-byte output buffer):

    buffer_result=-1 reason=bad codelengths bytes=

b. Unmutated Rust core:

    buffer_result=fail len=0 reason=Some(Msg("bad codelengths")) bytes=

c. Rust core with ONLY `!= -> ==` at `zlib.rs:63:25`:

    buffer_result=ok len=0 reason=None bytes=

**c differs.** The mutant succeeds with an empty output; C and unmutated Rust reject at the
distance-table build. This is the shape the Z1 hypothesis predicted: the over-subscribed table is
never used, so skipping its check is observable.

Positive control, same input:

    unmutated:      buffer_result=fail len=0 reason=Some(Msg("bad codelengths")) bytes=
    52 > -> ==:     buffer_result=fail len=0 reason=Some(Msg("bad sizes")) bytes=

The method detects that mutation (different reason), so the kill above is not a build artifact.

## Verdict

**KILLED.** A8B-Z1, applied as a distance-table-only over-subscription with a valid literal table
and no distance decode, distinguishes `zlib.rs:63:25: != -> ==`: C and unmutated Rust fail
`bad codelengths`, the mutant returns success with 0 bytes.

Caveat: this is a diagnostic vector, not a scored rerun; no mutation count changed. The shape is
specific: the distance table must be over-subscribed and have no zero-size length after the
overflow, and the data must not use a distance code.

## Files

- New: this file and `evidence/stb_image/Z1B_INPUT_2026-11-05.bin`.
- Operator log: `docs/OPERATOR_LOG.md` (instruction logged first, commit `7f15f51`).
- No other file changed; the scratch copy is outside the repository.
