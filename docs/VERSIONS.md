# VERSIONS — what the evidence was measured with

Recorded 2026-10-16 (M2, reproducible-from-a-clean-clone). `rust-toolchain.toml` pins the Rust side automatically; everything else here is manual, and `REPRODUCE.md` should fail loudly when a version differs.

| tool | version | why it matters |
|---|---|---|
| rustc / cargo | **1.99.0** (b940084d7 2026-09-28) | builds the core, harness, shim and `verimun-diff`; pinned by `rust-toolchain.toml` |
| clang / LLVM | **23.1.1** | builds the C oracle, its workers, and the stated equivalence build (`clang -O2 -fwrapv -DSTBI_NO_SIMD`, `worker_release_nosimd`) |
| cargo-mutants | **27.1.0** | produces every mutation figure. Behavior is version-specific: 27.1.0's `--list` adds `info.rs:154:9` to any `--re` selection, which is why A6d tested 50 mutants for a 49-name pattern |
| cargo-fuzz | **0.13.2** | the 30-minute PNG and JPEG fuzz runs |
| python3 | 3.x (stdlib only) | `tools/*.py`; no third-party packages are imported |
| bash | 5.x | every script here uses `set -u`/`set -euo pipefail`, arrays and process substitution |

## Host the frozen numbers were measured on

```
nproc: 12 (x86-64)
RAM: 64 GB
OS: Linux (CachyOS), kernel 7.2.9-2-cachyos
/home on NVMe, 954 GB, ~71 GB free during the A6f runs
```

Resource notes that belong with the numbers, not in a footnote:

* `/tmp` is **tmpfs** on this host. Mutation campaigns must run with a disk-backed `TMPDIR` (`~/.cache/...`), and long runs must not be children of an interactive session - see `evidence/stb_image/ENV_FAILURE_INVESTIGATION_20261015.md`.
* The A6b/A6c failures were test-time thread-spawn errors and compiler panics under four concurrent jobs; they did not recur at `-j 2` with disk-backed scratch. A reproducer at a different concurrency may see them, and the rule is that a compiler panic is an infrastructure failure, never "unviable".
