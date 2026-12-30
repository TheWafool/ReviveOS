"""kit.py ORB.png FONT.ttf OUT_DIR: the pictures of the repair stick's start menu. Needs numpy and Pillow."""
import sys, numpy as np
from PIL import Image, ImageDraw, ImageFont
orb, font, out = sys.argv[1:4]; W, H = 1920, 1080
y, x = np.mgrid[0:H, 0:W] / H
glow = np.exp(-(((x - 1.55) / .75) ** 2 + ((y - .18) / .55) ** 2))[..., None]
img = np.array([6, 32, 40]) * (1 - glow * .9) + np.array([20, 112, 128]) * glow * .9
img += (np.random.default_rng(1).random((H, W, 1)) - .5) * 1.6  # no bands
im = Image.fromarray(np.clip(img, 0, 255).astype("uint8")).convert("RGBA")
o = Image.open(orb).convert("RGBA").resize((150, 150), Image.LANCZOS); im.alpha_composite(o, (222, 150))
d = ImageDraw.Draw(im); f = lambda n: ImageFont.truetype(font, n)
d.text((400, 168), "ReviveOS repair kit", font=f(56), fill="#F2F6F7"); d.text((402, 242), "Choose what to start", font=f(28), fill="#BCD0D5")
im.convert("RGB").save(out + "/back.png", optimize=True)
def slices(name, w, h, r, top, bottom, line):
    s = Image.new("RGBA", (w * 4, h * 4)); g = Image.new("RGBA", s.size)
    for i in range(h * 4):
        t = i / (h * 4 - 1); ImageDraw.Draw(g).line([(0, i), (w * 4, i)], fill=tuple(int(a + (b - a) * t) for a, b in zip(top, bottom)) + (255,))
    m = Image.new("L", s.size); ImageDraw.Draw(m).rounded_rectangle([0, 0, w * 4 - 1, h * 4 - 1], r * 4, fill=255); s.paste(g, (0, 0), m)
    ImageDraw.Draw(s).rounded_rectangle([2, 2, w * 4 - 3, h * 4 - 3], r * 4, outline=line, width=4); s = s.resize((w, h), Image.LANCZOS)
    e = min(r + 1, (w - 1) // 2, (h - 1) // 2); X, Y = [0, e, w - e, w], [0, e, h - e, h]
    for j, v in enumerate("n_s"):
        for i, u in enumerate("w_e"):
            k = (v + u).strip("_") or "c"; s.crop((X[i], Y[j], X[i + 1], Y[j + 1])).save(f"{out}/{name}_{k}.png")
slices("pick", 40, 40, 5, (120, 236, 246), (28, 176, 196), "#A8F4FA"); slices("bar", 12, 24, 3, (36, 132, 154), (36, 132, 154), "#24849A")
