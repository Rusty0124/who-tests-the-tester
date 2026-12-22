#!/usr/bin/env bash
# Regression test for tools/verify_anticheat.sh failure propagation.
# Runs the check in a throwaway copy of the tree: it must exit 0 clean, and exit non-zero once
# a known violation is planted. Nothing in the real tree is modified.
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
T="${1:-stb_image}"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
rsync -a --exclude evidence --exclude target --exclude .git --exclude build "$ROOT/" "$TMP/"
rc_clean=0
( cd "$TMP" && bash tools/verify_anticheat.sh "$T" ) > "$TMP/clean.log" 2>&1 || rc_clean=$?
printf 'unsafe fn _planted_violation() {}\n' >> "$TMP/targets/$T/core/src/lib.rs"
rc_planted=0
( cd "$TMP" && bash tools/verify_anticheat.sh "$T" ) > "$TMP/planted.log" 2>&1 || rc_planted=$?
echo "clean tree exit=$rc_clean ; planted violation exit=$rc_planted"
grep '^FAIL' "$TMP/planted.log" | head -3
if [ "$rc_clean" != 0 ]; then echo "SELFTEST FAIL: clean tree returned $rc_clean"; tail -5 "$TMP/clean.log"; exit 1; fi
if [ "$rc_planted" = 0 ]; then echo "SELFTEST FAIL: planted violation did not fail the check"; exit 1; fi
grep -q '^FAIL core has zero' "$TMP/planted.log" || { echo "SELFTEST FAIL: violation not reported"; exit 1; }
echo "SELFTEST PASS: clean tree exit 0, planted violation exit $rc_planted and reported"
