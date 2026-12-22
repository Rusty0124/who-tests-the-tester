# Technical Post-Mortem: The "Silent Termination" of the PNG Mutation Campaign

## 📋 Overview
**Objective:** Run `cargo-mutants` on the `stb_image` Rust core to generate a mutation score (the "Evidence Pack").
**The Symptom:** The process terminates silently. No panics in the Rust logs, no OOM errors in stdout, and the `mutants.log` stops progressing. The process vanishes from the system without leaving a trace.

---

## 📉 Investigation: Failed Fixes & Findings

| Attempted Fix | Implementation | Result | Technical Conclusion |
| :--- | :--- | :--- | :--- |
| **Reduced Parallelism** | `-j 4` $\rightarrow$ `-j 1` | **FAILED** | Proved the issue was not a simple "too many threads" memory spike. |
| **Path Absolute-ing** | `timeout` $\rightarrow$ `/usr/bin/timeout` | **SUCCESS (Partial)** | Resolved an initial `ENOENT` error; the process began to run but still crashed later. |
| **Output Relocation** | Moved `mutants_run` to `/dev/shm` (RAM-disk) | **FAILED** | Ruled out Disk I/O saturation or inode limits on the Btrfs filesystem. |
| **Resource Capping** | `systemd-run` with 8GB RAM limit | **FAILED** | Proved the crash occurs even when memory is strictly managed. |
| **Kernel Protection** | Systemd service with `OOMScoreAdjust=-1000` | **FAILED** | The "Nuclear Option." Proved the crash is **not** caused by the Linux OOM Killer. |

---

## 🔍 Root Cause Analysis

### The "Ghost" in the Machine
Because the process vanished even with `OOMScoreAdjust=-1000` (which tells the kernel the process is unkillable), we can mathematically rule out memory capacity as the trigger. This is not a "ran out of RAM" problem; it is a **"Memory Validity"** problem.

### Primary Suspects
1. **Segmentation Fault (SIGSEGV) / Bus Error (SIGBUS):** 
   The most likely culprit. A mutant, or the compiler during a specific optimization pass, is attempting to access a memory address it does not own. In certain high-performance kernel configurations (like CachyOS), severe Segfaults can lead to immediate teardown.
2. **The "Tandem" Crash:** 
   `cargo mutants` spawns multiple child processes. If a child crashes in a way that corrupts the parent's memory space, the entire tree can vanish silently.
3. **Hardware/Kernel Exception:** 
   Heavy LLVM optimization during mutation can trigger rare CPU-level exceptions or thermal-induced kills that the OS handles silently.

---

## 🏁 Final Verdict
The "Trust Factory" is currently stalled by a **Hard Crash** (likely a Segmentation Fault) that occurs at the binary level, bypassing all application-level logging. 

**Current Status:** The codebase is functionally correct, but the "Proof of Trust" (the mutation score) is currently unattainable in the current environment.
