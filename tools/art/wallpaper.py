#!/usr/bin/env python3
"""wallpaper.py OUT_DIR [plain|night|dusk]: the default wallpaper and its soft copy, or another one. Needs numpy and Pillow.
Teal light from below, a heartbeat of light, and the glossy bubble R in the middle."""
import sys, math
import numpy as np
from PIL import Image, ImageDraw, ImageFilter
W, H = 2560, 1440
kind = sys.argv[2] if len(sys.argv) > 2 else ""
y, x = np.mgrid[0:H, 0:W].astype(np.float32); u, v = (x - W / 2) / H, (y - H / 2) / H
def rgb(h): return np.array([int(h[i:i+2], 16) / 255 for i in (0, 2, 4)], np.float32)
def smooth(a, b, t): t = np.clip((t - a) / (b - a), 0, 1); return t * t * (3 - 2 * t)
r = np.sqrt((u * .72) ** 2 + ((v - .16) * 1.05) ** 2)
stops = {"night": [(0, "1F5F70"), (.16, "154A5A"), (.38, "0C3340"), (.66, "07212B"), (1.0, "030F15")],
         "dusk": [(0, "FFD9A0"), (.14, "F0A56A"), (.32, "B8605C"), (.60, "4A3658"), (1.0, "121B30")]}.get(
    kind, [(0, "7FE0E6"), (.16, "37B0C0"), (.38, "12788A"), (.66, "084B59"), (1.0, "04262F")])
img = np.zeros((H, W, 3), np.float32) + rgb(stops[-1][1])
for (a, ca), (b, cb) in zip(stops, stops[1:]):
    m = (r >= a) & (r < b); t = smooth(a, b, r)[..., None]; img = np.where(m[..., None], rgb(ca) * (1 - t) + rgb(cb) * t, img)
def add(layer, col, k=1.0):
    global img; l = (layer * k)[..., None] * rgb(col); img = 1 - (1 - np.clip(img, 0, 1)) * (1 - np.clip(l, 0, 1))
for ang, wide, k in ((-.95, .06, .10), (-.55, .10, .13), (-.2, .05, .08), (.25, .09, .12), (.62, .06, .09), (1.02, .10, .10)):
    a = np.arctan2(u, .75 - v) - ang; add(np.exp(-(a / wide) ** 2) * smooth(.05, .5, np.hypot(u, .75 - v)) * smooth(1.6, .5, np.hypot(u, .75 - v)), "BFF6FA", k)
for k, (amp, off, thick, power) in enumerate(((.10, .30, .0035, .5), (.13, .335, .0022, .35), (.08, .37, .005, .28), (.15, .41, .0018, .3))):
    c = off + amp * np.sin(u * 1.55 + k * .8) * .8; dist = np.abs(v - c); fade = smooth(-1.0, .1, u) * smooth(1.05, .2, u)
    add(np.exp(-(dist / thick) ** 2) * fade, "FFFFFF", power); add(np.where(v > c, np.exp(-(v - c) / .10), 0) * fade, "6FE0EA", power * .28)
def mask(draw, blur=0):
    im = Image.new("L", (W, H)); draw(ImageDraw.Draw(im)); im = im.filter(ImageFilter.GaussianBlur(blur)) if blur else im; return np.asarray(im, np.float32) / 255
if not kind:
    s = 13.2; ox, oy = W / 2 - 45.5 * s, H / 2 - 24.5 * s; P = lambda p: (ox + p[0] * s, oy + p[1] * s)
    beat = [(-60, 25), (7, 25), (9.5, 19), (12, 25), (14, 25), (18, 3), (23, 41), (27, 25), (66, 25), (70, 25), (74, 9), (79, 37), (82.5, 25), (85, 20), (87.5, 25), (155, 25)]
    def line(w): return lambda d: d.line([P(p) for p in beat], fill=255, width=w, joint="curve")
    side = smooth(-1.0, -.25, u) * smooth(1.0, .25, u)
    add(mask(line(26), 26) * side, "4FE6F2", 1.0); add(mask(line(12), 6) * side, "8FF6FC", .9); add(mask(line(6), 1) * side, "FFFFFF", .95)
    bowl = [(34, 8)] + [(46 + 9 * math.cos(math.radians(a)), 16 + 8 * math.sin(math.radians(a))) for a in range(-90, 91, 5)] + [(34, 24)]
    def letter(w, dy=0):
        def f(d):
            for l in ([(34, 8), (34, 37)], bowl, [(43, 25), (55, 37)]):
                q = [(a, b + dy) for a, b in map(P, l)]; d.line(q, fill=255, width=int(w * s), joint="curve")
                for a, b in q: d.ellipse([a - w * s / 2, b - w * s / 2, a + w * s / 2, b + w * s / 2], fill=255)
        return f
    add(mask(letter(15), 60), "9FF8FF", .75)
    sh = mask(letter(12.5, 26), 24)[..., None]; img = img * (1 - .55 * sh) + rgb("03222A") * .55 * sh
    body = mask(letter(12), 1.2); inner = mask(letter(10.6), 5); t = np.clip((y - P((0, 2))[1]) / (41 * s), 0, 1)[..., None]
    col = rgb("4FD8E6") * (1 - t) + rgb("0C8296") * t; edge = np.clip(body - inner, 0, 1)[..., None]
    col = col * (1 - .55 * edge) + rgb("D8FCFF") * .55 * edge
    gloss = mask(letter(9.4), 3) * smooth(.60, .02, t[..., 0]) * (1 - .55 * smooth(-.005, .005, v + .055 + .05 * u * u)); col = 1 - (1 - col) * (1 - gloss[..., None] * .62)
    low = mask(letter(8.5), 16) * smooth(.55, 1, t[..., 0]); col = 1 - (1 - col) * (1 - low[..., None] * rgb("5FF0FA") * .55)
    img = img * (1 - body[..., None]) + col * body[..., None]
img += (np.random.default_rng(1).random((H, W, 1), np.float32) - .5) / 128          # against visible steps
im = Image.fromarray((np.clip(img, 0, 1) * 255).astype(np.uint8))
if kind: im.save(f"{sys.argv[1]}/{kind}.jpg", quality=90); sys.exit()
im.save(sys.argv[1] + "/wallpaper.jpg", quality=91)
im.resize((320, 180)).filter(ImageFilter.GaussianBlur(9)).save(sys.argv[1] + "/wallpaper-soft.jpg", quality=90)
