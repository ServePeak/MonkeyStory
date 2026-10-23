#!/usr/bin/env python3
"""Decode the runner's game-data stream and inventory everything in it.

The stream is not stored plainly: the asset payload is shuffled with a 256-byte
key, and the runner undoes that in FUN_00481884 (0x00481884), which our
decompilation reads as:

    skip_a = read_dword(); skip_b = read_dword();
    skip skip_a dwords;  key = read 256 bytes;  skip skip_b dwords;
    inv[key[i]] = i                              for i in 0..255
    length = read_dword(); payload = read length bytes
    for i = length-1 downto 1:
        payload[i] = inv[payload[i]] - payload[i-1] - i          (mod 256)
    for i = length-1 downto 0:
        j = max(0, i - key[i & 0xFF]);  swap(payload[i], payload[j])

The preamble is found by search rather than by offset: its payload must run
exactly to the end of the file, and the key must be a permutation of 0..255.

The decoded stream then reads, as the loader does:

    u32 filler_dwords                       dwords of filler
    u32 version, u32 count (twice)          two empty sections
    u32 version, u32 count                  constants: count name/value pairs,
                                            each a u32 length plus bytes
    then sections until the stream ends:
        u32 version, u32 count
        count records, each a u32 length plus a zlib stream or raw bytes
        and every record opens with u32 version, u32 name_len, name

    unshuffle_inventory.py <exe> [--dump-stream OUT] [--names N]

Prints the inventory: filler size, the constants, and every section with its
record count, total decoded size and first few record names.
"""

import struct
import sys
import zlib
from collections import Counter

VERSION_CODES = {0x2BC, 0x2C6, 0x320}
ZLIB_HEADERS = {b'\x78\x01', b'\x78\x5e', b'\x78\x9c', b'\x78\xda'}
HEADER = 0x1E8480


def u32(b, o):
    return struct.unpack_from('<I', b, o)[0]


def unshuffle(key, payload):
    """Exactly the two passes in FUN_00481884."""
    inv = bytearray(256)
    for i, b in enumerate(key):
        inv[b] = i
    for i in range(len(payload) - 1, 0, -1):
        payload[i] = (inv[payload[i]] - payload[i - 1] - i) & 0xFF
    for i in range(len(payload) - 1, -1, -1):
        j = max(0, i - key[i & 0xFF])
        payload[i], payload[j] = payload[j], payload[i]
    return payload


def find_block(image, start):
    total = len(image)
    for offset in range(start, total - 8):
        skip_a = u32(image, offset)
        if skip_a > 100_000:
            continue
        skip_b = u32(image, offset + 4)
        if skip_b > 100_000:
            continue
        key_at = offset + 8 + skip_a * 4
        len_at = key_at + 256 + skip_b * 4
        if len_at + 4 > total:
            continue
        payload_len = u32(image, len_at)
        payload_at = len_at + 4
        if payload_len == total - payload_at and payload_len > 16:
            return offset, key_at, payload_at, payload_len
    return None


def decode(exe):
    image = open(exe, 'rb').read()
    if u32(image, HEADER) != 0x12D591:
        raise SystemExit('no gamedata header at 0x%x' % HEADER)
    block = find_block(image, HEADER)
    if block is None:
        raise SystemExit('no transform preamble found')
    offset, key_at, payload_at, payload_len = block
    key = image[key_at:key_at + 256]
    payload = bytearray(image[payload_at:payload_at + payload_len])
    unshuffle(key, payload)
    print('preamble 0x%x, key 0x%x, payload 0x%x..0x%x (%d bytes), key is a permutation: %s'
          % (offset, key_at, payload_at, payload_at + payload_len, payload_len,
             sorted(key) == list(range(256))))
    return bytes(payload)


def payload_of(blob):
    if len(blob) > 2 and blob[:2] in ZLIB_HEADERS:
        try:
            return zlib.decompress(blob), 'zlib'
        except zlib.error:
            pass
    return blob, 'raw'


def take_len_prefixed(stream, at):
    ln = u32(stream, at)
    return stream[at + 4:at + 4 + ln], at + 4 + ln


def record_name(record):
    """A record opens with a dword, then a length-prefixed name."""
    if len(record) < 8:
        return None
    n = u32(record, 4)
    if not (0 < n < 256) or 8 + n > len(record):
        return None
    try:
        name = record[8:8 + n].decode('latin1')
    except Exception:
        return None
    if not all(32 <= ord(c) < 127 for c in name):
        return None
    return name


def inventory(stream, names):
    filler = u32(stream, 0)
    # After the filler comes a 24-byte header: a zero dword, a dword that is
    # 0x64573 in this build, and 16 bytes that read like a serial or hash. Then
    # the sections begin, as the loader's own reader expects.
    at = 4 + filler * 4 + 4 + 4 + 16
    print('filler: %d dwords (%d bytes); then 24 bytes: zero=%d, word=0x%x, serial=%s'
          % (filler, filler * 4, u32(stream, 4 + filler * 4),
             u32(stream, 8 + filler * 4),
             stream[12 + filler * 4:28 + filler * 4].hex()))

    empties = 0
    while empties < 2 and u32(stream, at) in VERSION_CODES and u32(stream, at + 4) == 0:
        empties += 1
        at += 8
    print('empty sections:', empties)

    constants = []
    if u32(stream, at) in VERSION_CODES:
        at += 4
        count = u32(stream, at)
        at += 4
        for _ in range(count):
            k, at = take_len_prefixed(stream, at)
            v, at = take_len_prefixed(stream, at)
            constants.append((k.decode('latin1', 'replace'), v.decode('latin1', 'replace')))
    print('constants: %d %s' % (len(constants), constants[:8]))

    sections = []
    while at + 8 <= len(stream):
        version = u32(stream, at)
        count = u32(stream, at + 4)
        if version not in VERSION_CODES or count > 200_000:
            break
        cursor = at + 8
        recs = []
        for _ in range(count):
            ln = u32(stream, cursor)
            if ln == 0 or cursor + 4 + ln > len(stream):
                break
            data, kind = payload_of(stream[cursor + 4:cursor + 4 + ln])
            recs.append((record_name(data), ln, len(data), kind))
            cursor += 4 + ln
        sections.append((version, count, recs, at))
        at = cursor
    print('sections: %d, covering %d of %d bytes of the decoded stream' % (len(sections), at, len(stream)))
    for i, (version, count, recs, at) in enumerate(sections):
        size = sum(r[2] for r in recs)
        kinds = Counter(r[3] for r in recs)
        sample = [r[0] for r in recs[:names] if r[0]]
        print('  %2d 0x%07x version 0x%x records %5d decoded %10d bytes %s' % (i, at, version, count, size, dict(kinds)))
        if sample:
            print('      first names: %s' % ', '.join(sample))
    print('total records: %d' % sum(len(s[2]) for s in sections))
    return sections


def main():
    if len(sys.argv) < 2:
        print(__doc__)
        return 2
    names = 6
    if '--names' in sys.argv:
        names = int(sys.argv[sys.argv.index('--names') + 1])
    stream = decode(sys.argv[1])
    if '--dump-stream' in sys.argv:
        path = sys.argv[sys.argv.index('--dump-stream') + 1]
        open(path, 'wb').write(stream)
        print('decoded stream written to', path)
    inventory(stream, names)
    return 0


if __name__ == '__main__':
    sys.exit(main())
