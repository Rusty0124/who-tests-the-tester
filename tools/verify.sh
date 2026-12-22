#!/usr/bin/env bash
# Full verification pipeline for one target. Usage: tools/verify.sh <target> [--quick]
# Common gates (anti-cheat, fmt, clippy, stamp) live here; target-specific evidence runs in targets/<t>/verify_target.sh.
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"; cd "$ROOT"
T="${1:-stb_image}"; MODE="${2:-full}"
EVD="evidence/$T"; mkdir -p "$EVD"
fail=0; step(){ echo "== $*"; }
run(){ if "$@"; then echo "   ok"; else echo "   FAILED: $*"; fail=1; fi; }
# evidence from this run only (never mix revisions): truncate the per-run files, then stamp
{ git rev-parse HEAD; git status --porcelain -- targets tools Cargo.toml Cargo.lock Makefile | head -n 30; date -Is; } > "$EVD/stamp.txt"
: > "$EVD/diff_run.jsonl"
step "anti-cheat checks";                 run tools/verify_anticheat.sh "$T"
step "corpus manifest";                   run tools/check_corpus.sh "$T"
step "rustfmt";                           run cargo fmt --all -- --check
step "clippy -D warnings (whole workspace, all targets)"; run cargo clippy --workspace --all-targets -q -- -D warnings
python3 -I tools/summarize.py "clippy:$T" "unsafe:$T"
if [ -x "targets/$T/verify_target.sh" ]; then step "target evidence runs"; run "targets/$T/verify_target.sh" "$MODE"; fi
step "report";                            run python3 -I tools/report.py
exit $fail
