#!/usr/bin/env bash
# Every symbol of the C default build (evidence/stb_image/abi_inventory.txt) must be exported by the shim.
set -u
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"; LIB="$1"; OUT="$ROOT/evidence/stb_image/abi_check.txt"
nm "$LIB" 2>/dev/null | awk '$2=="T"{print $3}' | sort -u > /tmp/shim_syms.$$
missing=$(comm -23 <(sort -u "$ROOT/evidence/stb_image/abi_inventory.txt") /tmp/shim_syms.$$)
n=$(wc -l < "$ROOT/evidence/stb_image/abi_inventory.txt"); m=$(echo -n "$missing" | grep -c .)
{ echo "abi: $((n-m))/$n symbols exported by the shim"; [ -n "$missing" ] && echo "MISSING: $missing"; echo "RESULT: $([ "$m" = 0 ] && echo PASS || echo FAIL)"; } | tee "$OUT"
rm -f /tmp/shim_syms.$$; [ "$m" = 0 ]
