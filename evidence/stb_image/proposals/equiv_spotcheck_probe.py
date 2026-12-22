#!/usr/bin/env python3
# Equivalence spot-check: build the hand-crafted differential inputs.
#   usage: equiv_spotcheck_probe.py OUTDIR
# The three inputs target the three mutants:
#   jpeg_dht_stale_fast_ac.jpg  -> core/src/jpeg.rs:98:21  (fast < 255  vs  fast == 255)
#   bmp16_c0_h40.bmp            -> core/src/info.rs:30:29  (31 << 10     vs  31 >> 10)
#   gif89a_maxdims.gif          -> core/src/info.rs:392:17 (w > MAX_DIM  vs  w == MAX_DIM)
# No backslash escapes appear in this file; all byte values are plain integers.
import os
import sys

FF = 0xFF


def le16(v):
    return bytes([v & 255, (v >> 8) & 255])


def le32(v):
    return bytes([v & 255, (v >> 8) & 255, (v >> 16) & 255, (v >> 24) & 255])


def be16(v):
    return bytes([(v >> 8) & 255, v & 255])


def marker(m, payload):
    return bytes([FF, m]) + be16(len(payload) + 2) + payload


def dht_payload(table_id, counts, values):
    assert len(counts) == 16, counts
    assert sum(counts) == len(values), (sum(counts), len(values))
    assert max(counts) <= 255
    return bytes([table_id]) + bytes(counts) + bytes(values)


def jpeg_dht_stale_fast_ac():
    """A baseline JPEG whose AC table 0 is built twice.

    DHT #1: 256 symbols (255 of length 8, one of length 9); the last symbol
    (index 255, whose RS byte we set to 0x01) is written into values[255].
    DHT #2: 255 symbols, all length 8. This leaves values[255] = 0x01 in place
    while size[255] is reset to 0, and leaves fast[510] / fast[511] as the
    0xff not-accelerated sentinel (255 codes of length 8 cover only indexes
    0..509 of the 512-entry 9-bit table).

    The entropy bits are 0 (DC code) then 111111110 (an AC index of 510, i.e. a
    hole). With the unmutated comparison (fast < 255) the hole is skipped and the
    slow path reports "bad huffman code"; with the mutated comparison
    (fast == 255) the stale values[255] / size[255] produce a non-zero
    fast_ac[510] and the decoder takes the fast path instead.
    """
    out = [bytes([FF, 0xD8])]                       # SOI
    out.append(marker(0xDB, bytes([0x00]) + bytes([1] * 64)))   # DQT (all ones)
    out.append(marker(0xC4, dht_payload(0x00, [1] + [0] * 15, [0x00])))  # DC table 0
    counts_a = [0, 0, 0, 0, 0, 0, 0, 255, 1, 0, 0, 0, 0, 0, 0, 0]
    out.append(marker(0xC4, dht_payload(0x10, counts_a, [0] * 255 + [0x01])))
    counts_b = [0, 0, 0, 0, 0, 0, 0, 255, 0, 0, 0, 0, 0, 0, 0, 0]
    out.append(marker(0xC4, dht_payload(0x10, counts_b, [0] * 255)))
    sof = bytes([8]) + be16(8) + be16(8) + bytes([1]) + bytes([1, 0x11, 0])
    out.append(marker(0xC0, sof))                   # SOF0 8x8, 1 component
    sos = bytes([1]) + bytes([1, 0x00]) + bytes([0, 63, 0])
    out.append(marker(0xDA, sos))                   # SOS
    out.append(bytes([0x7F, 0x80, 0x00, 0x00, 0x00, 0x00]))  # entropy bits
    out.append(bytes([FF, 0xD9]))                   # EOI
    return b"".join(out)


def bmp(wide, high, planes, bpp, compress, hsz, masks=None, ma_file=0):
    """A BMP file whose DIB header is exactly what bmp_parse_header reads."""
    assert hsz in (40, 56, 108, 124)
    dib = le32(hsz) + le32(wide) + le32(high) + le16(planes) + le16(bpp) + le32(compress)
    dib += le32(0) * 5                              # sizeof, hres, vres, colorsused, maximportant
    if hsz == 56:
        dib += le32(0) * 4
    if compress == 3 and bpp in (16, 32) and hsz in (40, 56):
        assert masks is not None
        dib += le32(masks[0]) + le32(masks[1]) + le32(masks[2])
    if hsz in (108, 124):
        m = masks if masks is not None else (0, 0, 0, ma_file)
        dib += le32(m[0]) + le32(m[1]) + le32(m[2]) + le32(m[3])
        dib += le32(0)                              # color space
        dib += le32(0) * 12                         # color space parameters
        if hsz == 124:
            dib += le32(0) * 4
    pix = bytes([(i * 7) & 255 for i in range(64)])
    off = 14 + len(dib)
    size = off + len(pix)
    return b"BM" + le32(size) + le32(0) + le32(off) + dib + pix


def gif(w, h, tag=b"GIF89a"):
    # header only: w, h, flags, bgindex, ratio (gif_header_info stops there)
    return tag + le16(w) + le16(h) + bytes([0x00, 0x00, 0x00, 0x3B])


def main():
    outdir = sys.argv[1]
    os.makedirs(outdir, exist_ok=True)
    files = {
        "jpeg_dht_stale_fast_ac.jpg": jpeg_dht_stale_fast_ac(),
        # 16-bpp BI_RGB with hsz 40: reaches info.rs:30 (the mutated line)
        "bmp16_c0_h40.bmp": bmp(3, 3, 1, 16, 0, 40),
        # 16-bpp BI_RGB with the V4 header: reaches the same defaults via line 134
        "bmp16_c0_h108_ma0.bmp": bmp(3, 3, 1, 16, 0, 108, ma_file=0),
        "bmp16_c0_h108_maff.bmp": bmp(3, 3, 1, 16, 0, 108, ma_file=0xFF000000),
        # 32-bpp BI_RGB (control: the 32-bpp default above the mutated line)
        "bmp32_c0_h40.bmp": bmp(3, 3, 1, 32, 0, 40),
        "bmp32_c0_h124.bmp": bmp(3, 3, 1, 32, 0, 124, ma_file=0xFF000000),
        # 16-bpp BI_BITFIELDS (the compress == 3 branch, masks read from the file)
        "bmp16_c3_h40.bmp": bmp(3, 3, 1, 16, 3, 40, masks=(0xF800, 0x07E0, 0x001F)),
        # GIF: maximal 16-bit dimensions (the largest value the guard can see)
        "gif89a_maxdims.gif": gif(0xFFFF, 0xFFFF),
        "gif87a_maxdims.gif": gif(0xFFFF, 0xFFFF, tag=b"GIF87a"),
        "gif89a_8x8.gif": gif(8, 8),
    }
    for name, data in files.items():
        p = os.path.join(outdir, name)
        with open(p, "wb") as f:
            f.write(data)
        print("wrote", p, len(data), "bytes")


if __name__ == "__main__":
    main()
