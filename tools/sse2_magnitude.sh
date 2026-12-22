#!/usr/bin/env bash
# sse2_magnitude.sh: how big is the difference between stb_image's SSE2 and scalar JPEG paths?
# Read-only for the repo: builds 3 tiny C programs in a temp dir, runs them over every JPEG in the
# interop corpus dirs, writes ONE new report file in evidence/stb_image/ (never overwrites).
# Run from anywhere inside the repo:   bash tools/sse2_magnitude.sh
# Uses CC (default gcc). To repeat with clang:   CC=clang bash tools/sse2_magnitude.sh
set -u
ROOT="$(git rev-parse --show-toplevel)" || exit 1
cd "$ROOT" || exit 1
CC="${CC:-gcc}"
U="$ROOT/targets/stb_image/upstream"
[ -f "$U/stb_image.h" ] || { echo "missing $U/stb_image.h"; exit 1; }
GEN="$ROOT/build/stb_image/gen_corpus"
[ -d "$GEN" ] || { echo "missing $GEN : run 'make interop' once so the generated corpus exists, then retry"; exit 1; }
W="$(mktemp -d)"
OUT="$ROOT/evidence/stb_image/sse2_magnitude_${CC}_$(date +%Y%m%d_%H%M%S).txt"

cat > "$W/dump.c" <<'EOF'
#define STB_IMAGE_IMPLEMENTATION
#include "stb_image.h"
#include <stdio.h>
/* load with req_comp=0 (as stored), write "w h comp\n" + raw bytes, or "FAIL\n" */
int main(int argc, char **argv) {
  int w, h, c;
  unsigned char *p = stbi_load(argv[1], &w, &h, &c, 0);
  FILE *o = fopen(argv[2], "wb");
  if (!o) return 4;
  if (!p) { fprintf(o, "FAIL\n"); fclose(o); return 3; }
  fprintf(o, "%d %d %d\n", w, h, c);
  fwrite(p, 1, (size_t)w * h * c, o);
  fclose(o);
  stbi_image_free(p);
  return 0;
}
EOF

# sse2   = default build (SSE2 path), scalar = STBI_NO_SIMD, ubsan = scalar + abort on signed overflow
$CC -O2 -fwrapv -w -I"$U" "$W/dump.c" -lm -o "$W/d_sse2" || exit 1
$CC -O2 -fwrapv -w -DSTBI_NO_SIMD -I"$U" "$W/dump.c" -lm -o "$W/d_scalar" || exit 1
$CC -O1 -w -DSTBI_NO_SIMD -fsanitize=signed-integer-overflow -fno-sanitize-recover=all -I"$U" "$W/dump.c" -lm -o "$W/d_ubsan" || exit 1

find "$GEN" "$ROOT/targets/stb_image/corpus" "$U/data" "$U/tests" -type f -iname '*.jpg' 2>/dev/null | sort > "$W/files.txt"
mkdir -p "$W/out"

cat > "$W/cmp.py" <<'EOF'
import os, re, subprocess, sys
W, ROOT, GEN, LOG = sys.argv[1:5]
files = [l.strip() for l in open(W + '/files.txt') if l.strip()]
def run(kind, f, i):
    o = f'{W}/out/{i}.{kind}'
    try:
        rc = subprocess.run([f'{W}/d_{kind}', f, o], capture_output=True, timeout=120).returncode
    except subprocess.TimeoutExpired:
        rc = 124
    data = open(o, 'rb').read() if os.path.exists(o) else b''
    if os.path.exists(o): os.remove(o)
    return rc, data
rows = []
for i, f in enumerate(files):
    r = {k: run(k, f, i) for k in ('sse2', 'scalar', 'ubsan')}
    rows.append((f, r))
def split(b):
    h, _, p = b.partition(b'\n'); return h, p
differ = []
for f, r in rows:
    (rs, s), (rc, c) = r['sse2'], r['scalar']
    if rs != rc or s != c:
        hs, ps = split(s); hc, pc = split(c)
        if hs != hc or len(ps) != len(pc):
            differ.append((f, None, None, r['ubsan'][0], 'shape/status differs'))
        else:
            d = [abs(x - y) for x, y in zip(ps, pc)]
            differ.append((f, max(d), sum(1 for x in d if x) / max(1, len(d)), r['ubsan'][0], ''))
ub = {f for f, r in rows if r['ubsan'][0] not in (0, 3)}
isgen = lambda f: f.startswith(GEN)
print(f'compiler: {os.environ.get("CC", "gcc")}')
print(f'JPEG files tested: {len(rows)}  (generated: {sum(isgen(f) for f,_ in rows)}, other: {sum(not isgen(f) for f,_ in rows)})')
print(f'SSE2 differs from scalar: {len(differ)}  (generated: {sum(isgen(d[0]) for d in differ)}, other: {sum(not isgen(d[0]) for d in differ)})')
mx = [d[1] for d in differ if d[1] is not None]
if mx:
    mx_s = sorted(mx)
    print(f'max per-channel difference over all differing files: {max(mx)}')
    print(f'per-file max difference: median {mx_s[len(mx_s)//2]}, 90th pct {mx_s[int(len(mx_s)*0.9)]}, files with max<=1: {sum(1 for m in mx if m<=1)}, max<=4: {sum(1 for m in mx if m<=4)}, max>16: {sum(1 for m in mx if m>16)}')
    fr = sorted(d[2] for d in differ if d[2] is not None)
    print(f'fraction of bytes that differ inside a differing file: median {fr[len(fr)//2]:.4f}, max {fr[-1]:.4f}')
print(f'shape/status differences (size, channels or fail/ok differs): {sum(1 for d in differ if d[1] is None)}')
print(f'files where the scalar build aborts on signed overflow (UB): {len(ub)}; of those, files that also differ SSE2 vs scalar: {len(ub & {d[0] for d in differ})}')
# cross-check against the earlier interop log (clang -O1, different driver)
try:
    logged = set(re.findall(r'(gen_\d+)\.jpg', ''.join(l for l in open(LOG) if l.startswith('DIFF(jpeg)'))))
    ours = {re.search(r'(gen_\d+)\.jpg', d[0]).group(1) for d in differ if isgen(d[0])}
    print(f'cross-check vs {os.path.basename(LOG)}: logged {len(logged)}, ours {len(ours)}, in both {len(logged & ours)}, only logged {sorted(logged-ours)[:10]}, only ours {sorted(ours-logged)[:10]}')
except Exception as e:
    print('cross-check skipped:', e)
print()
print('per-file (name, max diff, fraction bytes differing, scalar-UB-abort rc):')
for f, m, fr, u, note in differ:
    print(os.path.relpath(f, ROOT), m, None if fr is None else round(fr, 4), u, note)
EOF

CC="$CC" python3 -I "$W/cmp.py" "$W" "$ROOT" "$GEN" "$ROOT/evidence/stb_image/jpeg_logs/interop_jpeg_sse2.txt" | tee "$OUT"
echo
echo "report written to: $OUT"
rm -rf "$W"
