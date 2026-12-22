# HARDENING.md - Evidence Stabilization Phase

This document tracks the "Gap Analysis" identified by the Red Team panel (Grok, DeepSeek, ChatGPT). The goal is to transition the project from a "Demo" to a "Proven Gate."

## 🚨 Critical Blockers (Must be done before any new features)
- [ ] **Classify Fuzz Crashes:** Locate and classify the 3 crash artifacts in `fuzz_png`.
  - [ ] Crash 1: [ ] C Bug [ ] Rust Bug [ ] Deliberate Fix
  - [ ] Crash 2: [ ] C Bug [ ] Rust Bug [ ] Deliberate Fix
  - [ ] Crash 3: [ ] C Bug [ ] Rust Bug [ ] Deliberate Fix
- [ ] **Reconcile MORNING.md:** Fix contradictory status (e.g., JPEG "not translated" vs "translated").
- [ ] **Clean Git Tree:** Commit all changes and regenerate all evidence from a single, clean commit SHA.
- [ ] **Stabilize stamp.txt:** Ensure `stamp.txt` matches the head commit.

## 🛠️ Verification Hardening
- [ ] **Per-Module Mutation Score:** Run `cargo-mutants` on PNG only.
  - [ ] Establish baseline pass.
  - [ ] Run mutation campaign.
  - [ ] List and analyze all surviving mutants.
- [ ] **Fuzzing Duration:** Extend `fuzz_png` to a full 30-minute gate.
- [ ] **Performance Baseline:** Finalize `bench.json` for PNG and document 1.5x fail line.

## 🎯 Next Milestone: The Boss Fight
- [ ] **JPEG Scalar:** Once PNG is bulletproof, begin JPEG translation (no `std::arch` in core).
- [ ] **Divergence Log:** Every JPEG divergence must be classified in `divergences.md`.
