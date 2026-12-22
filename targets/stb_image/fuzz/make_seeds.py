#!/usr/bin/env python3
"""Seed corpus for a fuzz target: every corpus file of the given magic families with a few control-byte prefixes."""
import sys, pathlib
ROOT = pathlib.Path(__file__).resolve().parents[3]
fams, out = sys.argv[1].split(","), pathlib.Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)
def fam(b):
    if b.startswith(b"\x89PNG\r\n\x1a\n"): return "png"
    if b.startswith(b"\xff\xd8"): return "jpeg"
    if b.startswith(b"GIF8"): return "gif"
    if b.startswith(b"BM"): return "bmp"
    if b.startswith(b"8BPS"): return "psd"
    if b.startswith(b"#?"): return "hdr"
    if b.startswith(b"\x53\x80\xf6\x34"): return "pic"
    if b[:2] in (b"P5", b"P6"): return "pnm"
    return "other"
n = 0
ctl = [(0, 0, 0, 0), (0, 4, 1, 0), (3, 3, 0, 1), (4, 0, 0, 0), (5, 0, 0, 0), (6, 0, 0, 1)]
for d in ["targets/stb_image/upstream/tests/pngsuite", "targets/stb_image/corpus", "targets/stb_image/upstream/data", "targets/stb_image/upstream/tests/pbm", "build/stb_image/gen_corpus"]:
    for p in sorted((ROOT / d).rglob("*")):
        if not p.is_file(): continue
        b = p.read_bytes()
        if len(b) > 6000 or fam(b) not in fams: continue
        for i, (op, rc, fl, mode) in enumerate(ctl):
            (out / f"{p.stem}_{i}").write_bytes(bytes([op, rc, fl, mode, 2, 1, 2, 3]) + b)
            n += 1
print(n, "seeds")
