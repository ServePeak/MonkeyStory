#!/usr/bin/env python3
"""Minimal PE reader for the analysis tools.

Enough to walk the image the way the tools need to: map a virtual address to its
bytes, read integers, and pull C and Pascal strings out of the file.
"""

import struct


class Image:
    def __init__(self, path):
        self.path = path
        with open(path, 'rb') as fh:
            self.d = fh.read()
        pe = struct.unpack_from('<I', self.d, 0x3c)[0]
        self.pe = pe
        nsec = struct.unpack_from('<H', self.d, pe + 6)[0]
        optsz = struct.unpack_from('<H', self.d, pe + 20)[0]
        self.base = struct.unpack_from('<I', self.d, pe + 24 + 28)[0]
        sec0 = pe + 24 + optsz
        self.secs = []
        for i in range(nsec):
            o = sec0 + 40 * i
            name = self.d[o:o + 8].rstrip(b'\0').decode('latin1')
            vs, va, rs, ro = struct.unpack_from('<IIII', self.d, o + 8)
            ch = struct.unpack_from('<I', self.d, o + 36)[0]
            self.secs.append({
                'name': name,
                'va': self.base + va,
                'vsize': vs,
                'raw': ro,
                'rawsize': rs,
                'exec': bool(ch & 0x20000000),
                'init': bool(ro and rs),
            })
        self.secs.sort(key=lambda s: s['va'])

    def sec_at(self, va):
        for s in self.secs:
            if s['va'] <= va < s['va'] + s['vsize']:
                return s
        return None

    def offset(self, va):
        """File offset for a virtual address, or None."""
        s = self.sec_at(va)
        if s is None or not s['init']:
            return None
        delta = va - s['va']
        if delta < 0 or delta >= s['rawsize']:
            return None
        return s['raw'] + delta

    def raw(self, va, n):
        off = self.offset(va)
        if off is None or off + n > len(self.d):
            return None
        return self.d[off:off + n]

    def dword(self, va):
        b = self.raw(va, 4)
        return None if b is None else struct.unpack('<I', b)[0]

    def word(self, va):
        b = self.raw(va, 2)
        return None if b is None else struct.unpack('<H', b)[0]

    def in_exec(self, va):
        s = self.sec_at(va)
        return bool(s and s['exec'])

    def shortstring(self, va, maxlen=128):
        """Delphi ShortString: length byte then that many characters."""
        b = self.raw(va, 1)
        if not b:
            return None
        n = b[0]
        if n == 0 or n > maxlen:
            return None
        s = self.raw(va + 1, n)
        if s is None or len(s) != n:
            return None
        try:
            t = s.decode('latin1')
        except Exception:
            return None
        if not all(32 <= ord(c) < 127 for c in t):
            return None
        return t

    def cstring(self, va, maxlen=256):
        """NUL-terminated C string, used for the builtin registry's names."""
        s = self.raw(va, maxlen)
        if s is None:
            return None
        end = s.find(b'\0')
        if end <= 0:
            return None
        try:
            t = s[:end].decode('latin1')
        except Exception:
            return None
        if not all(32 <= ord(c) < 127 for c in t):
            return None
        return t
