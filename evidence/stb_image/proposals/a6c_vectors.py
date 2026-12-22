#!/usr/bin/env python3
# A6c triage (2026-10-14): fixed vectors for the header input classes the `headers` generator never reaches.
# Usage: python3 -I a6c_vectors.py OUTDIR   -> writes one OUTDIR/NAME.bin per vector.
# The C outcome of every vector is in a6c_vectors_c_oracle.txt (upstream stb_image.h, -O2 -fwrapv -DSTBI_NO_SIMD).
import os
import struct
import sys


def u16(x):
    return struct.pack('<H', x & 0xffff)


def u32(x):
    return struct.pack('<I', x & 0xffffffff)


def b16(x):
    return struct.pack('>H', x & 0xffff)


def bmp(hsz, bpp, comp=0, w=4, h=4, planes=1, offset=54, masks=None, total=None):
    d = b'BM' + u32(0) + u16(0) + u16(0) + u32(offset) + u32(hsz)
    if hsz == 12:
        d += u16(w) + u16(h) + u16(planes) + u16(bpp)
    else:
        d += u32(w) + u32(h) + u16(planes) + u16(bpp) + u32(comp) + u32(0) * 5
        if hsz == 56:
            d += u32(0) * 4
        if hsz in (40, 56) and comp == 3:
            d += b''.join(u32(m) for m in masks[:3])
        if hsz in (108, 124):
            m = masks or (0, 0, 0, 0)
            d += b''.join(u32(x) for x in m) + u32(0x73524742) + u32(0) * 12
            if hsz == 124:
                d += u32(0) * 4
    total = total or len(d) + 64
    return d + bytes((i * 7) & 0xff for i in range(total - len(d)))


def tga(cmt, it, w, h, bpp, cmap_bpp=0, desc=0, extra=64):
    d = (bytes([0, cmt, it]) + u16(0) + u16(256 if cmt else 0) + bytes([cmap_bpp]) + u16(0) + u16(0)
         + u16(w) + u16(h) + bytes([bpp, desc]))
    return d + bytes((i * 13 + 5) & 0xff for i in range(extra))


def pic(x, y, packets, trailing=16, pict=True):
    d = (bytes([0x53, 0x80, 0xF6, 0x34]) + bytes(84) + (b'PICT' if pict else b'XXXX')
         + b16(x) + b16(y) + bytes(8))
    for (ch, sz, ty, chan) in packets:
        d += bytes([ch, sz, ty, chan])
    return d + bytes(trailing)


V = {}
# ---- BMP: every vector has planes == 1 and a valid header size (the two fields the generator almost never gets)
V['B01_v3_bpp32_c0'] = bmp(40, 32, 0)
V['B02_v3_bpp24_c0_offset0'] = bmp(40, 24, 0, offset=0)
V['B03_v3_bpp24_c1_rle'] = bmp(40, 24, 1)
V['B04_v3_bpp24_c3'] = bmp(40, 24, 3, masks=(1, 2, 4))
V['B05_v3_bpp16_c3_masks_eq'] = bmp(40, 16, 3, masks=(0, 0, 0))
V['B06_v3_bpp32_c3_masks_eq'] = bmp(40, 32, 3, masks=(7, 7, 7))
V['B07_v3_bpp16_c3_masks_565'] = bmp(40, 16, 3, masks=(0xF800, 0x07E0, 0x001F))
V['B08_v3_bpp16_c3_r_eq_g'] = bmp(40, 16, 3, masks=(0x7C00, 0x7C00, 0x001F))
V['B09_v3_bpp16_c3_g_eq_b'] = bmp(40, 16, 3, masks=(0x7C00, 0x001F, 0x001F))
V['B10_v4_bpp24_c0'] = bmp(108, 24, 0)
V['B11_v5_bpp24_c0'] = bmp(124, 24, 0)
V['B12_v4_bpp32_c0_filema0'] = bmp(108, 32, 0, masks=(0, 0, 0, 0))
V['B13_v5_bpp24_c0_len300'] = bmp(124, 24, 0, total=300)
V['B13b_v4_bpp24_c0_len300'] = bmp(108, 24, 0, total=300)
V['B14_v4_bpp24_cneg_ma_ff000000'] = bmp(108, 24, -1, masks=(0, 0, 0, 0xff000000))
V['B14b_v4_bpp24_cneg_ma_00ff0000'] = bmp(108, 24, -1, masks=(0, 0, 0, 0x00ff0000))
V['B15_os2_hsz12_bpp24'] = bmp(12, 24)
V['B16_v3_offset_neg'] = bmp(40, 24, 0, offset=-1)
V['B17_v2_hsz56_bpp32_c0'] = bmp(56, 32, 0)
V['B18_v3_bpp16_c0'] = bmp(40, 16, 0)
# ---- TGA: dimension 1, and colormapped images with a valid palette entry size
V['T01_rgb24_w1'] = tga(0, 2, 1, 5, 24)
V['T02_rgb24_h1'] = tga(0, 2, 5, 1, 24)
V['T03_grey8_1x1'] = tga(0, 3, 1, 1, 8)
V['T04_cmap_pal24_idx8'] = tga(1, 1, 4, 4, 8, cmap_bpp=24)
V['T05_cmap_pal24_idx16'] = tga(1, 9, 4, 4, 16, cmap_bpp=24)
V['T06_cmap_pal24_idx24'] = tga(1, 1, 4, 4, 24, cmap_bpp=24)
V['T07_cmap_pal15_idx8'] = tga(1, 1, 4, 4, 8, cmap_bpp=15)
# ---- PIC: "PICT" tag at offset 88, and a well-formed packet chain (size byte 8, >= 1 byte after it)
V['P01_rgba'] = pic(8, 8, [(0, 8, 0, 0xF0)])
V['P02_rgb'] = pic(8, 8, [(0, 8, 0, 0xE0)])
V['P03_alpha_only'] = pic(8, 8, [(0, 8, 0, 0x10)])
V['P04_dims_65535x4096'] = pic(65535, 4096, [(0, 8, 0, 0xE0)])
V['P04b_dims_4097x65520'] = pic(4097, 65520, [(0, 8, 0, 0xE0)])
V['P05_10_chained_then_end'] = pic(8, 8, [(1, 8, 0, 0x80)] * 10 + [(0, 8, 0, 0x70)])
V['P06_9_chained_then_end'] = pic(8, 8, [(1, 8, 0, 0x80)] * 9 + [(0, 8, 0, 0x70)])
V['P07_no_PICT_tag'] = pic(8, 8, [(0, 8, 0, 0xF0)], pict=False)
# ---- HDR: a header line around the 1023-byte token limit, and whitespace before the resolution numbers
R = b'#?RADIANCE\n'
F = b'FORMAT=32-bit_rle_rgbe\n'
for n in (1021, 1022, 1023, 1024, 1025):
    V[f'H01_line{n}_then_format'] = R + b'x' * n + b'\n' + F + b'\n-Y 3 +X 4\n' + bytes(8)
V['H02_line1023_format_suffix'] = R + b'x' * 1023 + F + b'\n-Y 3 +X 4\n' + bytes(8)
V['H03_y_two_spaces'] = R + F + b'\n-Y  3 +X 4\n' + bytes(8)
V['H04_x_tab'] = R + F + b'\n-Y 3 +X \t4\n' + bytes(8)
V['H05_y_vt_ff_cr'] = R + F + b'\n-Y \x0b\x0c\r3 +X 4\n' + bytes(8)
V['H06_signs'] = R + F + b'\n-Y +3 +X -4\n' + bytes(8)

if __name__ == '__main__':
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    for k, v in V.items():
        with open(os.path.join(out, k + '.bin'), 'wb') as f:
            f.write(v)
    print(len(V), 'vectors')
