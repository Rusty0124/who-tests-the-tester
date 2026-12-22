#!/usr/bin/env python3
# Dumps a JPEG marker walk: for each segment the marker byte, its offset, the segment
# length, and (for DHT segments) the table id, the 16 count bytes, n, and the first and
# last value byte.  Used to verify the structure of the crafted vector built by
# equiv_spotcheck_probe.py.  Usage: jpeg_parse.py FILE.jpg
import sys

d = open(sys.argv[1], "rb").read()
assert d[0:2] == bytes([0xFF, 0xD8]), "no SOI"
i = 2
while i < len(d):
    if d[i] != 0xFF:
        print("entropy data starts at", hex(i), ":", d[i:i + 8].hex())
        break
    m = d[i + 1]
    if m == 0xD9:
        print("EOI at", hex(i))
        break
    L = (d[i + 2] << 8) | d[i + 3]
    seg = d[i + 4:i + 2 + L]
    line = "marker %02x at %s len %d payload %d" % (m, hex(i), L, len(seg))
    if m == 0xC4:
        counts = list(seg[1:17])
        n = sum(counts)
        vals = seg[17:17 + n]
        line += " table=%02x counts=%s n=%d values[0]=%02x values[n-1]=%02x" % (
            seg[0], counts, n, vals[0], vals[-1])
    print(line)
    i += 2 + L
