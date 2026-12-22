#!/usr/bin/env bash
set -u
cd /home/l/overnight-rust-2-clone || exit 1
U=targets/stb_image/upstream; CF="-I$U -w -fno-strict-aliasing"
clang $CF -O2 -fwrapv -DSTBI_NO_SIMD -ftrivial-auto-var-init=zero \
  '-DSTBI_MALLOC(sz)=calloc(1,(sz))' '-DSTBI_REALLOC(p,n)=realloc((p),(n))' '-DSTBI_FREE(p)=free((p))' \
  targets/stb_image/oracle/worker.c -Itargets/stb_image/oracle -lm -o /tmp/worker_rn_zerostack || { echo BUILD_FAIL; exit 1; }
W=build/stb_image/workers
cp -p "$W/worker_release_nosimd" /tmp/worker_release_nosimd.orig
cp /tmp/worker_rn_zerostack "$W/worker_release_nosimd"
export SB_ORACLE=release_nosimd
OUT=/tmp/all273.txt; : > "$OUT"
n=0; nz=0; tot=0
for f in evidence/stb_image/divergences/png-1m/div_png_*; do
  rm -f /tmp/one.jsonl
  ./target/fastcheck/sbdiff corpus --file "$f" --subject core --json /tmp/one.jsonl --quiet >/dev/null 2>&1
  d=$(grep -o '"divergences":[0-9]*' /tmp/one.jsonl | head -1 | cut -d: -f2)
  d=${d:-NA}
  n=$((n+1)); tot=$((tot+d))
  if [ "$d" != "0" ]; then nz=$((nz+1)); echo "$f $d" >> "$OUT"; fi
done
echo "FILES=$n FILES_WITH_DIVERGENCE=$nz TOTAL_DIVERGENCES=$tot" | tee -a "$OUT"
cp -p /tmp/worker_release_nosimd.orig "$W/worker_release_nosimd"
echo 'worker restored' >> "$OUT"
echo ALL273_DONE >> "$OUT"
