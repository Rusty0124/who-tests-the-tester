#!/usr/bin/env python3
"""A6f triage: byte-level vectors for the 10 class-K survivors of the 21 non-equivalent A6f misses.

Pure byte construction; no harness/core/test file is touched.  Writes one .bin per vector plus a
sha256 manifest, so a reviewer can reproduce them and run them through the C oracle (a6f_c_oracle.c)
and through the fixed-vector differential proposed in A6F_GENERATORS.md.

Vectors (mutant -> vector that separates it from the C)
  H07_hdr_y_neg_overflow    info.rs:455:67  -Y value below LONG_MIN      -> 455:67 (+ -> *)
  H08_hdr_token_len1024     info.rs:427:39  -Y line of 1024 bytes        -> 427:39 (- -> + and - -> /)
  N01_pnm_x_eq_214748364    info.rs:536:18  width == 214748364           -> 536:18 (> -> ==, > -> >=), 536:67 (> -> <)
  N02_pnm_x_gt_214748364    info.rs:536:30  width == 214748365           -> 536:30 (|| -> &&)
  N03_pnm_x_overflow_panic  info.rs:536:67  width == 2147483648          -> 536:67 (> -> ==), kill by overflow panic
  N04_pnm_then_hdr_shift    info.rs:536:67  width 2147483647 + HDR head  -> 536:67 (> -> == and > -> >=)
  J00_control_dc1_1x1       control: minimal baseline JPEG the C decodes
  J02_dc16_k_eq_codebits    jpeg.rs:571:21  16-bit code, exactly 16 valid bits -> 571:21 (k > code_bits -> >=)
  J03_dc16_code_not_found   jpeg.rs:572:20  (control: the k == 17 window)     -> separates nothing; see TRIAGE_A6F.md
"""
import hashlib, os, struct, sys

OUT = sys.argv[1] if len(sys.argv) > 1 else "/home/l/.cache/triage21/vectors"
os.makedirs(OUT, exist_ok=True)

SOI = bytes([0xFF, 0xD8])
EOI = bytes([0xFF, 0xD9])

def seg(marker, body):
    return bytes([0xFF, marker]) + struct.pack(">H", len(body) + 2) + body

DQT = seg(0xDB, bytes([0x00]) + bytes([1] * 64))

def sof(marker, w, h, comps):
    body = bytes([8]) + struct.pack(">H", h) + struct.pack(">H", w) + bytes([len(comps)])
    for (cid, hv, tq) in comps:
        body += bytes([cid, hv, tq])
    return seg(marker, body)

def dht(tc, th, counts, values):
    assert len(counts) == 16 and sum(counts) == len(values)
    return seg(0xC4, bytes([(tc << 4) | th]) + bytes(counts) + bytes(values))

def sos(comps, ss, se, ah, al):
    body = bytes([len(comps)])
    for (cid, q) in comps:
        body += bytes([cid, q])
    body += bytes([ss, se, ((ah << 4) | al)])
    return seg(0xDA, body)

DHT_DC1 = dht(0, 0, [1] + [0] * 15, [0x00])
DHT_AC1 = dht(1, 0, [1] + [0] * 15, [0x00])
DHT_DC16 = dht(0, 0, [0] * 15 + [1], [0x00])

files = []
def write(name, data):
    with open(os.path.join(OUT, name), "wb") as f:
        f.write(data)
    files.append((name, hashlib.sha256(data).hexdigest(), len(data)))

RADIANCE = b"#?RADIANCE\n"
FORMAT = b"FORMAT=32-bit_rle_rgbe\n"

h07 = RADIANCE + FORMAT + b"\n" + b"-Y -99999999999999999999 +X 4\n" + bytes(8)
write("H07_hdr_y_neg_overflow.bin", h07)

h08 = RADIANCE + FORMAT + b"\n" + b"-Y 8" + b" " * 1015 + b"+X 16\n" + bytes(8)
write("H08_hdr_token_len1024.bin", h08)

n01 = b"P6\n214748364 4\n255\n" + bytes(8)
write("N01_pnm_x_eq_214748364.bin", n01)

n02 = b"P6\n214748365 4\n255\n" + bytes(8)
write("N02_pnm_x_gt_214748364.bin", n02)

n03 = b"P6\n2147483648 4\n255\n" + bytes(8)
write("N03_pnm_x_overflow_panic.bin", n03)

n04 = b"P6\n2147483647#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 2 +X 3\n" + bytes(8)
write("N04_pnm_then_hdr_shift.bin", n04)

ent = bytes([0x3F])
j00 = SOI + DQT + sof(0xC0, 1, 1, [(1, 0x11, 0)]) + DHT_DC1 + DHT_AC1 + sos([(1, 0x00)], 0, 63, 0, 0) + ent + EOI
write("J00_control_dc1_1x1.bin", j00)

j02 = SOI + DQT + sof(0xC0, 1, 1, [(1, 0x11, 0)]) + DHT_DC16 + DHT_AC1 + sos([(1, 0x00)], 0, 63, 0, 0) + bytes([0x00, 0x00]) + EOI
write("J02_dc16_k_eq_codebits.bin", j02)

j03 = SOI + DQT + sof(0xC0, 1, 1, [(1, 0x11, 0)]) + DHT_DC16 + DHT_AC1 + sos([(1, 0x00)], 0, 63, 0, 0) + bytes([0x80]) + EOI
write("J03_dc16_code_not_found.bin", j03)

with open(os.path.join(OUT, "MANIFEST.txt"), "w") as f:
    for (n, s, l) in files:
        f.write("%-30s %6d bytes  sha256=%s\n" % (n, l, s))
for (n, s, l) in files:
    print("%-30s %6d bytes  sha256=%s" % (n, l, s))
print("vectors in", OUT)
