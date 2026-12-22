# Stop-gate integrity report during the A6c triage session (2026-10-14) — not acted on

At the end of the A6c MISSED triage session (output: `TRIAGE_A6C.md`, `proposals/`), `stop_gate.py` reported
166 integrity violations against base `13d037e6b3`. It asked for `git checkout <base> -- <path>` restores and a DEVLOG
entry.

**Not restored. The operator needs to decide.** Reasons:

* None of the 166 paths was written in this session. This session only created new untracked files under
  `evidence/stb_image/` (plus scratch files in `/tmp`).
* `13d037e` is an ancestor of HEAD, 42 commits back. The flagged changes are committed history by `overnight-run`:
  `516897c` (2026-10-12, guard: measurement_lock.sh protection), `46f691d` (2026-10-13, cjson: vendor upstream
  v1.7.19, which is all 163 `targets/cjson/upstream/` additions), `fb171ee` (2026-10-13, cjson: anticheat/verification
  script). `M tools/measurement_lock.sh` was already uncommitted in the working tree when this session started.
* Doing the restore would revert human-owned guard/anti-cheat files and delete the vendored cJSON upstream copy. The
  session was also explicitly limited to new files under `evidence/stb_image/`. Following the "take the conservative
  option" rule: change nothing and flag it.

Probable cause (not verified): the stop gate's base ref (`13d037e`) is stale compared with `origin/main`/HEAD, or
those commits were never reviewed against the integrity rules. Either way, the operator has to decide.
