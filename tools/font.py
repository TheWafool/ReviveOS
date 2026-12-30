#!/usr/bin/env python3
"""font.py FONT.otf: writes revive/src/font/HEIGHT.bin for the text screen (needs Pillow, fontTools).
Each file: 256 little-endian u16 characters, then 256 glyphs. Only 256 glyphs, because the
Linux text screen loses half its colors with more."""
import struct, sys
from pathlib import Path
from fontTools.ttLib import TTFont
from PIL import Image, ImageDraw, ImageFont

DRAWN = "─│┌┐└┘├┤┬┴┼▀▄█▌▐←↑→↓►◄▲▼■√•"
want = [chr(c) for c in range(0x20, 0x7F)] + list(DRAWN)
want += list("…“”‘’„–—€™œŒšŠžŽŸłŁąęśćżźńőűğşıİĄĘŚĆŻŹŃ") + [chr(c) for c in range(0xA0, 0x100)]
SIZES = {16: 14, 24: 20, 32: 27, 48: 40, 64: 54}
S = 8                                    # drawn this many times larger, then reduced

def shape(c, w, h):
    im = Image.new("L", (w * S, h * S)); d = ImageDraw.Draw(im); W, H = w * S, h * S
    t = max(1, round(h / 16)) * S; cx, cy = (w // 2) * S, (h // 2) * S
    l, r, u, b = {"─": (1, 1, 0, 0), "│": (0, 0, 1, 1), "┌": (0, 1, 0, 1), "┐": (1, 0, 0, 1), "└": (0, 1, 1, 0), "┘": (1, 0, 1, 0),
                  "├": (0, 1, 1, 1), "┤": (1, 0, 1, 1), "┬": (1, 1, 0, 1), "┴": (1, 1, 1, 0), "┼": (1, 1, 1, 1)}.get(c, (0,) * 4)
    box = lambda x0, y0, x1, y1: d.rectangle([x0, y0, x1 - 1, y1 - 1], fill=255) if x1 > x0 and y1 > y0 else None
    if l: box(0, cy, cx + t, cy + t)
    if r: box(cx, cy, W, cy + t)
    if u: box(cx, 0, cx + t, cy + t)
    if b: box(cx, cy, cx + t, H)
    if c in "▀▄█▌▐": box(*{"▀": (0, 0, W, H // 2), "▄": (0, H // 2, W, H), "█": (0, 0, W, H), "▌": (0, 0, W // 2, H), "▐": (W // 2, 0, W, H)}[c])
    m, q = H * .5, W * .36                # middle of the line of text, half size of a sign
    p = lambda *v: d.polygon([(W / 2 + x * q, m + y * q) for x, y in v], fill=255)
    line = lambda *v: d.line([(W / 2 + x * q, m + y * q) for x, y in v], fill=255, width=int(t * 1.25), joint="curve")
    if c == "►": p((-.7, -1), (.9, 0), (-.7, 1))
    if c == "◄": p((.7, -1), (-.9, 0), (.7, 1))
    if c == "▲": p((-1, .7), (0, -.9), (1, .7))
    if c == "▼": p((-1, -.7), (0, .9), (1, -.7))
    if c == "■": p((-.8, -.8), (.8, -.8), (.8, .8), (-.8, .8))
    if c == "•": d.ellipse([W / 2 - q * .5, m - q * .5, W / 2 + q * .5, m + q * .5], fill=255)
    if c == "√": line((-1, .1), (-.3, .9), (1, -1))
    if c in "←→↑↓":
        turn = {"→": lambda x, y: (x, y), "←": lambda x, y: (-x, y), "↓": lambda x, y: (y, x), "↑": lambda x, y: (y, -x)}[c]
        line(turn(-1.1, 0), turn(1, 0)); line(turn(.2, -.8), turn(1, 0), turn(.2, .8))
    return im.resize((w, h), Image.BOX).point(lambda v: 255 if v > 127 else 0)

here = Path(__file__).resolve().parent.parent / "revive/src/font"
cmap = TTFont(sys.argv[1]).getBestCmap()
have = [c for c in want if c in DRAWN or ord(c) in cmap]
print("not in the font:", "".join(c for c in want if c not in have) or "nothing")
slots = [None] * 256
for c in have:
    if ord(c) < 0x7F: slots[ord(c)] = c
free = [i for i in range(1, 256) if slots[i] is None]
rest = [c for c in have if ord(c) >= 0x7F]
print("no room for:", "".join(rest[len(free):]) or "nothing")
for i, c in zip(free, rest): slots[i] = c
for h, size in SIZES.items():
    w, f = h // 2, ImageFont.truetype(sys.argv[1], size)
    out = b"".join(struct.pack("<H", ord(c) if c else 0) for c in slots)
    for c in slots:
        im = Image.new("L", (w, h))
        if c and c in DRAWN: im = shape(c, w, h)
        elif c:
            d = ImageDraw.Draw(im); d.fontmode = "1"
            d.text(((w - f.getlength(c)) / 2, round(h * .75)), c, font=f, fill=255, anchor="ls")
        px, stride = im.load(), (w + 7) // 8
        for y in range(h):
            row = bytearray(stride)
            for x in range(w):
                if px[x, y] > 127: row[x // 8] |= 128 >> x % 8
            out += bytes(row)
    (here / f"{h}.bin").write_bytes(out)
