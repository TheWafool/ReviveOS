#!/usr/bin/env python3
"""font.py TERMINUS_CONSOLEFONTS_DIR: writes revive/src/font/{16,24,32}.bin.
Each file: 256 little-endian u16 characters, then 256 glyphs. Only 256 glyphs, because the
Linux text screen loses half its colors with more."""
import gzip, struct, sys
from pathlib import Path

want = [chr(c) for c in range(0x20, 0x7F)]
want += list("─│┌┐└┘├┤┬┴┼╭╮╰╯▀▄█▌▐←↑→↓•…“”‘’„–—€™√►◄▲▼■œŒšŠžŽŸłŁąęśćżźńőűğşıİ")
want += [chr(c) for c in range(0xA0, 0x100)]
def load(path):
    d = gzip.open(path).read()
    if d[:2] == b"\x36\x04":
        n, size, at, h, w = 512 if d[2] & 1 else 256, d[3], 4, d[3], 8
        marks = struct.unpack(f"<{(len(d)-4-n*size)//2}H", d[4 + n * size:])
        groups, cur = [], []
        for m in marks:
            if m == 0xFFFF: groups.append(cur); cur = []
            else: cur.append(chr(m))
    else:
        _, _, at, _, n, size, h, w = struct.unpack("<8I", d[:32])
        groups = [[c for c in g.decode("utf-8", "ignore")] for g in d[at + n * size:].split(b"\xff")]
    return {c: d[at + i * size:at + (i + 1) * size] for i, g in enumerate(groups[:n]) for c in g}, size

def drawn(glyphs, size, w, h):
    """Half blocks and round corners, which the font does not have."""
    stride = size // h
    get = lambda g, x, y: g[y * stride + x // 8] >> (7 - x % 8) & 1
    def make(f):
        out = bytearray(size)
        for y in range(h):
            for x in range(w):
                if f(x, y): out[y * stride + x // 8] |= 128 >> x % 8
        return bytes(out)
    glyphs["▀"] = make(lambda x, y: y < h // 2); glyphs["▄"] = make(lambda x, y: y >= h // 2)
    glyphs["▌"] = make(lambda x, y: x < w // 2); glyphs["▐"] = make(lambda x, y: x >= w // 2)
    ys = [y for y in range(h) if get(glyphs["─"], 0, y)]; xs = [x for x in range(w) if get(glyphs["│"], x, 0)]
    cx, cy, t = (xs[0] + xs[-1]) / 2, (ys[0] + ys[-1]) / 2, len(ys)
    for c, dx, dy in (("╭", 1, 1), ("╮", -1, 1), ("╰", 1, -1), ("╯", -1, -1)):
        r = min(w - 1 - cx if dx > 0 else cx, w / 2)
        def f(x, y, dx=dx, dy=dy, r=r):
            u, v = (x - cx) * dx, (y - cy) * dy
            if u < -t / 2 or v < -t / 2: return False
            if u <= r and v <= r: return abs(((u - r) ** 2 + (v - r) ** 2) ** .5 - r) <= max(t / 2, .6)
            return (abs(v) < t / 2 and u > r) or (abs(u) < t / 2 and v > r)
        glyphs[c] = make(f)

here = Path(__file__).resolve().parent.parent / "revive/src/font"
for name, px in (("ter-v16b", 16), ("ter-v24b", 24), ("ter-v32b", 32)):
    glyphs, size = load(f"{sys.argv[1]}/{name}.psf.gz")
    drawn(glyphs, size, {16: 8, 24: 12, 32: 16}[px], px)
    have = [c for c in want if c in glyphs]
    missing = "".join(c for c in want if c not in glyphs)
    slots = [None] * 256
    for c in have:
        if ord(c) < 0x7F: slots[ord(c)] = c
    free = iter([i for i in range(1, 256) if slots[i] is None])
    for c in have:
        if ord(c) >= 0x7F:
            i = next(free, None)
            if i is None: missing += c; continue
            slots[i] = c
    chars = b"".join(struct.pack("<H", ord(c) if c else 0) for c in slots)
    body = b"".join(glyphs[c] if c else glyphs["?"] for c in slots)
    (here / f"{px}.bin").write_bytes(chars + body)
    print(px, len(have), "characters, left out:", missing)
