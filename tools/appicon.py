#!/usr/bin/env python3
"""Emit iOS AppIcon PNGs from the game's 32x32 art.

Usage: appicon.py <source.png> <out-dir>

iOS icons must be square and fully opaque, so the art's transparent
corners are composited over the game's panel colour and every size the
Info.plist's CFBundleIcons names is written. Pure python (struct+zlib),
because the CI runner has no PIL.
"""
import struct
import sys
import zlib

# The message panel's ground colour (gmgfx message paint's GROUND), the
# colour the game itself puts behind this art in its own dialogs.
BACKDROP = (0xF0, 0xF0, 0xF0)

# (file name, pixels) -- the set CFBundleIcons references plus the
# standard iOS slots, so any device class finds an exact match.
SIZES = [
    ("AppIcon20x20.png", 20), ("AppIcon20x20@2x.png", 40), ("AppIcon20x20@3x.png", 60),
    ("AppIcon29x29.png", 29), ("AppIcon29x29@2x.png", 58), ("AppIcon29x29@3x.png", 87),
    ("AppIcon40x40.png", 40), ("AppIcon40x40@2x.png", 80), ("AppIcon40x40@3x.png", 120),
    ("AppIcon60x60.png", 60), ("AppIcon60x60@2x.png", 120), ("AppIcon60x60@3x.png", 180),
    ("AppIcon76x76.png", 76), ("AppIcon76x76@2x.png", 152),
    ("AppIcon83.5x83.5@2x.png", 167),
    ("AppIcon1024x1024.png", 1024),
]


def read_png(path):
    d = open(path, 'rb').read()
    pos = 8
    idat = b''
    w = h = ct = None
    while pos < len(d):
        ln, = struct.unpack_from('>I', d, pos)
        tag = d[pos + 4:pos + 8]
        data = d[pos + 8:pos + 8 + ln]
        pos += 12 + ln
        if tag == b'IHDR':
            w, h, _bd, ct = struct.unpack('>IIBB', data[:10])
        elif tag == b'IDAT':
            idat += data
    raw = zlib.decompress(idat)
    ch = {0: 1, 2: 3, 4: 2, 6: 4}[ct]
    stride = w * ch
    out = bytearray()
    prev = bytearray(stride)
    p = 0
    for _ in range(h):
        f = raw[p]
        p += 1
        line = bytearray(raw[p:p + stride])
        p += stride
        if f == 1:
            for i in range(ch, stride):
                line[i] = (line[i] + line[i - ch]) & 0xFF
        elif f == 2:
            for i in range(stride):
                line[i] = (line[i] + prev[i]) & 0xFF
        elif f == 3:
            for i in range(stride):
                a = line[i - ch] if i >= ch else 0
                line[i] = (line[i] + ((a + prev[i]) >> 1)) & 0xFF
        elif f == 4:
            for i in range(stride):
                a = line[i - ch] if i >= ch else 0
                b = prev[i]
                c = prev[i - ch] if i >= ch else 0
                pp = a + b - c
                pa, pb, pc = abs(pp - a), abs(pp - b), abs(pp - c)
                pr = a if (pa <= pb and pa <= pc) else (b if pb <= pc else c)
                line[i] = (line[i] + pr) & 0xFF
        out += line
        prev = line
    rgba = bytearray(w * h * 4)
    for i in range(w * h):
        if ct == 6:
            rgba[i * 4:i * 4 + 4] = out[i * 4:i * 4 + 4]
        elif ct == 2:
            rgba[i * 4:i * 4 + 3] = out[i * 3:i * 3 + 3]
            rgba[i * 4 + 3] = 255
        elif ct == 4:
            rgba[i * 4] = rgba[i * 4 + 1] = rgba[i * 4 + 2] = out[i * 2]
            rgba[i * 4 + 3] = out[i * 2 + 1]
        elif ct == 0:
            rgba[i * 4] = rgba[i * 4 + 1] = rgba[i * 4 + 2] = out[i]
            rgba[i * 4 + 3] = 255
    return w, h, bytes(rgba)


def opaque_upscale(sw, sh, src, n):
    """Nearest-neighbour to n x n, composited opaque over BACKDROP."""
    out = bytearray(n * n * 4)
    for y in range(n):
        sy = min(y * sh // n, sh - 1)
        for x in range(n):
            sx = min(x * sw // n, sw - 1)
            si = (sy * sw + sx) * 4
            r, g, b, a = src[si], src[si + 1], src[si + 2], src[si + 3]
            if a != 255:
                r = (r * a + BACKDROP[0] * (255 - a)) // 255
                g = (g * a + BACKDROP[1] * (255 - a)) // 255
                b = (b * a + BACKDROP[2] * (255 - a)) // 255
            di = (y * n + x) * 4
            out[di:di + 4] = bytes((r, g, b, 255))
    return bytes(out)


def png_bytes(w, h, rgba):
    def chunk(tag, data):
        return (struct.pack('>I', len(data)) + tag + data
                + struct.pack('>I', zlib.crc32(tag + data) & 0xFFFFFFFF))
    raw = b''.join(b'\x00' + rgba[y * w * 4:(y + 1) * w * 4] for y in range(h))
    return (b'\x89PNG\r\n\x1a\n'
            + chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 6, 0, 0, 0))
            + chunk(b'IDAT', zlib.compress(raw, 9))
            + chunk(b'IEND', b''))


def main():
    src_path, out_dir = sys.argv[1], sys.argv[2]
    w, h, px = read_png(src_path)
    import os
    os.makedirs(out_dir, exist_ok=True)
    for name, n in SIZES:
        with open(os.path.join(out_dir, name), 'wb') as f:
            f.write(png_bytes(n, n, opaque_upscale(w, h, px, n)))
    print(f'wrote {len(SIZES)} icons to {out_dir}')


if __name__ == '__main__':
    main()
