#!/usr/bin/env python3
"""A6d triage: byte-level JPEG vectors for the 35 missed jpeg.rs mutants.

Every vector is a legal-enough JPEG that the upstream C parses; the point of each file is the
single structure the corresponding mutant mishandles.  Written to /tmp/a6d_vectors/.
No harness, core or test file is touched: pure byte construction.
"""
import hashlib, os, struct, sys

OUT = "/tmp/a6d_vectors"
os.makedirs(OUT, exist_ok=True)

SOI = bytes([0xFF, 0xD8])
EOI = bytes([0xFF, 0xD9])

def seg(marker, body):
    l = len(body) + 2
    return bytes([0xFF, marker]) + struct.pack(">H", l) + body

DQT = seg(0xDB, bytes([0x00]) + bytes([1] * 64))

def sof(marker, w, h, comps):
    # comps = list of (id, h<<4|v, tq)
    body = bytes([8]) + struct.pack(">H", h) + struct.pack(">H", w) + bytes([len(comps)])
    for (cid, hv, tq) in comps:
        body += bytes([cid, hv, tq])
    return seg(marker, body)

def dht(tc, th, counts, values):
    assert len(counts) == 16 and sum(counts) == len(values)
    return seg(0xC4, bytes([(tc << 4) | th]) + bytes(counts) + bytes(values))

def sos(comps, ss, se, ah, al):
    # comps = list of (id, (td<<4)|ta)
    body = bytes([len(comps)])
    for (cid, q) in comps:
        body += bytes([cid, q])
    body += bytes([ss, se, ((ah << 4) | al)])
    return seg(0xDA, body)

# one-symbol 1-bit DC table (value 0 = "diff 0") and one-symbol 1-bit AC table (value 0 = EOB)
DHT_DC1 = dht(0, 0, [1] + [0] * 15, [0x00])
DHT_AC1 = dht(1, 0, [1] + [0] * 15, [0x00])

# a 16-bit DC table (one code of length 16, symbol 0) -- code length == the mutant boundary
DHT_DC16 = dht(0, 0, [0] * 15 + [1], [0x00])

def write(name, data):
    with open(os.path.join(OUT, name), "wb") as f:
        f.write(data)
    return name, hashlib.sha256(data).hexdigest(), len(data)

files = []

# --- V-D0 control: minimal 1x1 baseline grayscale, decodes in the C (ret=1) -----------
ent = bytes([0x3F])  # DC code "0" + AC EOB code "0", padded with 1s
v = SOI + DQT + sof(0xC0, 1, 1, [(1, 0x11, 0)]) + DHT_DC1 + DHT_AC1 + sos([(1, 0x00)], 0, 63, 0, 0) + ent + EOI
files.append(write("jam_base_1x1.bin", v))

# --- V-D1 (305:18  l < 2 -> <=): an APP0 segment whose length field is exactly 2 ------
v = SOI + seg(0xE0, b"") + DQT + sof(0xC0, 1, 1, [(1, 0x11, 0)]) + DHT_DC1 + DHT_AC1 + sos([(1, 0x00)], 0, 63, 0, 0) + ent + EOI
files.append(write("jam_app0_len2.bin", v))

# --- V-D2 (279:26  n > 256 -> >=): a DHT that declares exactly 256 symbols ------------
counts = [0] * 16
counts[8] = 255   # 255 codes of length 9
counts[9] = 1     #   1 code  of length 10  -> n == 256
DHT_DC256 = dht(0, 0, counts, bytes(256))
ent256 = bytes([0x00, 0x3F])  # 9 zero bits (symbol 0) + 1 zero bit (AC EOB) + 1s padding
v = SOI + DQT + sof(0xC0, 1, 1, [(1, 0x11, 0)]) + DHT_DC256 + DHT_AC1 + sos([(1, 0x00)], 0, 63, 0, 0) + ent256 + EOI
files.append(write("jam_dht_n256.bin", v))

# --- V-D3 (1100:35  succ_high > 13 -> >=): progressive SOS with succ_high == 13 --------
# DC refinement scan (ss=0, se=0, ah=13, al=0) over one 1x1 block; one refinement bit = 1
v = SOI + DQT + sof(0xC2, 1, 1, [(1, 0x11, 0)]) + DHT_DC1 + DHT_AC1 + sos([(1, 0x00)], 0, 0, 13, 0) + bytes([0xC0]) + EOI
files.append(write("jam_prog_succ13.bin", v))

# --- V-D4 (572:20  delete -  in "return -1"): the "code not found" path (k == 17) ------
# 16-bit table, entropy starts with 0x80 -> the 16-bit window matches no code
v = SOI + DQT + sof(0xC0, 1, 1, [(1, 0x11, 0)]) + DHT_DC16 + DHT_AC1 + sos([(1, 0x00)], 0, 63, 0, 0) + bytes([0x80]) + EOI
files.append(write("jam_dc16_code_not_found.bin", v))

# --- V-D5 (571:21  k > code_bits -> >=): code length == valid bits (16 == 16) ----------
# same 16-bit table, entropy 00 00 then EOI: the top-up stops on the marker with 16 bits valid
v = SOI + DQT + sof(0xC0, 1, 1, [(1, 0x11, 0)]) + DHT_DC16 + DHT_AC1 + sos([(1, 0x00)], 0, 63, 0, 0) + bytes([0x00, 0x00]) + EOI
files.append(write("jam_dc16_k_eq_codebits.bin", v))

# --- V-D7 (368/371, 445:*, 1437:*): declared dimensions at the 16-bit field limit -----
v = SOI + DQT + sof(0xC0, 65535, 65535, [(1, 0x11, 0)]) + DHT_DC1 + DHT_AC1 + sos([(1, 0x00)], 0, 63, 0, 0) + ent + EOI
files.append(write("jam_dims_65535.bin", v))

# --- V-D6 (620:27  code_bits < 1 -> ==): drain the bit buffer inside a refinement run ----
# 1x1, one component: an AC-first scan puts 32 non-zero coefficients in the band, then an
# AC-refinement scan whose EOB symbol makes the decoder refine those 32 coefficients back to
# back (32 single-bit reads, no Huffman decode in between): the buffer (<= 32 valid bits)
# reaches exactly 0 inside the run -- the state the mutant no longer grows out of.
DHT_AC2 = dht(1, 0, [2] + [0] * 15, [0x00, 0x02])   # 1-bit codes: 0x00 = EOB, 0x02 = (run 0, size 2)

def bits_to_bytes(bits, stuff=True):
    bits += "1" * ((8 - len(bits) % 8) % 8)
    out = bytearray()
    for i in range(0, len(bits), 8):
        b = int(bits[i:i + 8], 2)
        out.append(b)
        if stuff and b == 0xFF:
            out.append(0x00)
    return bytes(out)

# AC first scan: 32 x (code "1" for symbol 0x02, magnitude bits "10" = +2) then EOB "0"
bits1 = "110" * 32 + "0"
# AC refinement scan: EOB code "0", then 16 zero refinement bits, then 16 one bits
bits2 = "0" + "0" * 16 + "1" * 16
v = (SOI + DQT + sof(0xC2, 1, 1, [(1, 0x11, 0)])
     + DHT_DC1 + DHT_AC2
     + sos([(1, 0x00)], 1, 63, 0, 0) + bits_to_bytes(bits1)
     + sos([(1, 0x00)], 1, 63, 1, 0) + bits_to_bytes(bits2)
     + EOI)
files.append(write("jam_prog_refine_drain.bin", v))

print("vectors in", OUT)
for (n, s, l) in files:
    print("%-32s %6d bytes  sha256=%s" % (n, l, s))
