# Builds the C oracles, the workers and the Rust crates, so a clean machine can reproduce the gates.
#
# UNTESTED: written 2026-10-16 on a host with no container runtime (no docker, podman or nix). Treat the first
# build as part of the M2 clean-clone test - if it fails, the failure is the useful output. Deliberately NOT run
# here: the long jobs (mutation, the 1M case differentials, the fuzz runs).
FROM ubuntu:24.04
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
      build-essential clang lld python3 curl ca-certificates git pkg-config \
    && rm -rf /var/lib/apt/lists/*
# Rust 1.99.0, matching rust-toolchain.toml; clang above matches docs/VERSIONS.md (23.1.1 on the measuring host).
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
      | sh -s -- -y --default-toolchain 1.99.0 --profile minimal --component rustfmt,clippy
ENV PATH=/root/.cargo/bin:$PATH
WORKDIR /verimun
COPY . .
# Cheap gates at build time: corpus integrity, then a build of all three crates.
RUN tools/check_corpus.sh \
 && cargo build --profile fastcheck -p stb_image-core -p stb_image-shim -p stb_image-harness
# To run the real checks (each takes minutes; the mutation campaigns are hours and belong outside a build):
#   docker build -t verimun .
#   docker run --rm -it verimun cargo test --profile fastcheck -p stb_image-harness -p stb_image-core
#   docker run --rm -it verimun tools/anticheat_selftest.sh
#   docker run --rm -it verimun make interop
#   docker run --rm -it verimun make verify-quick
CMD ["bash"]
