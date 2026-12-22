#!/usr/bin/env bash
# Verify a target's corpus against its SHA-256 manifest.
# Fails on a hash mismatch, a missing file, or a file the manifest does not list - a corpus that grew
# silently is not the frozen corpus. A target with no manifest is skipped, not failed.
# Usage: check_corpus.sh [TARGET] [--dir DIR]
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
T="stb_image"; DIR=""
for a in "$@"; do
  if [ "$a" = "--dir" ]; then DIR="__next__"; continue; fi
  if [ "$DIR" = "__next__" ]; then DIR="$a"; continue; fi
  case "$a" in -*) ;; *) T="$a" ;; esac
done
[ -n "$DIR" ] || DIR="$ROOT/targets/$T/corpus"
MAN="$DIR/MANIFEST.sha256"
if [ ! -f "$MAN" ]; then
  echo "check_corpus: skip (no manifest at $MAN)"
  exit 0
fi
cd "$DIR"
tmp="$(mktemp)"; trap 'rm -f "$tmp"' EXIT
if ! sha256sum -c --quiet MANIFEST.sha256 > "$tmp" 2>&1; then
  echo "check_corpus: FAIL - hash mismatch or missing file"
  cat "$tmp"
  exit 1
fi
listed="$(awk '{print $2}' MANIFEST.sha256 | sed 's/^[ *]//' | sort)"
actual="$(find . -type f ! -name MANIFEST.sha256 -printf '%P\n' | sort)"
if [ "$listed" != "$actual" ]; then
  echo "check_corpus: FAIL - the file set differs from the manifest"
  diff <(printf '%s\n' "$listed") <(printf '%s\n' "$actual") || true
  exit 1
fi
echo "check_corpus: ok ($(grep -c . MANIFEST.sha256) files, sha256 verified)"
