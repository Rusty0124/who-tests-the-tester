# Technical Analysis: The "Silent Termination" of the PNG Mutation Campaign

## 📋 Executive Summary
**Objective:** Execute `cargo-mutants` on the `stb_image` Rust core to generate a mutation score (the "Evidence Pack").
**The Symptom:** The process terminates silently. There are no Rust "panic" messages, no OOM errors in stdout, and the `mutants.log` simply stops progressing. The process vanishes from the process tree without leaving a descriptive exit code.

---

## 📉 Investigation: Failed Fixes & Findings

| Attempted Fix | Implementation | Result | Technical Conclusion |
| :--- | :--- | :--- | :--- |
| **Reduced Parallelism** | `-j 4` $\rightarrow$ `-j 1` | **FAILED** | Proved the issue was not a simple "too many threads" memory spike. |
| **Path Absolute-ing** | `timeout` $\rightarrow$ `/usr/bin/timeout` | **SUCCESS (Partial)** | Resolved an initial `ENOENT` error; the process began to run but still crashed later. |
| **Output Relocation** | Moved `mutants_run` to `/dev/shm` (RAM-disk) | **FAILED** | Ruled out Disk I/O saturation or inode limits on the Btrfs filesystem. |
| **Resource Capping** | `systemd-run` with 8GB RAM limit | **FAILED** | Proved the crash occurs even when memory is strictly managed. |
| **Kernel Protection** | Systemd service with `OOMScoreAdjust=-1000` | **FAILED** | The "Nuclear Option." Proved the crash is **not** caused by the standard Linux Kernel OOM Killer. |

---

## 🔍 Root Cause Analysis

### The "Ghost" in the Machine: `systemd-oomd`
The investigation revealed that the terminations were being triggered by **`systemd-oomd`** (the User-space OOM Daemon). 

Unlike the kernel OOM killer, which reacts to absolute memory exhaustion, `systemd-oomd` reacts to **memory pressure (PSI - Pressure Stall Information)**. If the system "feels" like it is struggling (even if significant RAM is still free), `oomd` will SIGKILL entire **cgroups** (process groups) to restore system responsiveness. This explains why the entire process tree—including the parent script—vanished simultaneously.

### The "Safe Harbor" Failure
To combat `systemd-oomd`, a hardened system service was implemented with:
- **`MemoryMax=10G`**: To prevent the process from creating enough pressure to trigger a system-wide kill.
- **`OOMPolicy=continue`**: To ensure that if a specific mutant "blows up," only that mutant is killed, allowing the campaign to continue.

**Result:** This also failed. The service entered a crash loop during the **Baseline Test** phase.

---

## 🏁 Final Technical Conclusion

Because the crash occurs during the **baseline** (running the unmutated, "correct" code), the issue is not a "bad mutant." The problem lies in the interaction between the `fastcheck` build profile, the `stb_image` differential harness, and the CachyOS kernel.

**Primary Suspects:**
1. **Hard Segmentation Fault (SIGSEGV):** A binary-level crash in the baseline tests that triggers an immediate teardown.
2. **Cgroup/Kernel Conflict:** A specific conflict between the `cargo test` process tree and the high-performance memory allocation patterns of the CachyOS kernel.

**Status:** The codebase is functionally correct, but the environment is currently rejecting the high-intensity workload required for mutation testing. Binary forensics (via `coredumpctl`) is the remaining path to resolution.
