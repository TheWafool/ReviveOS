#!/usr/bin/env python3
"""cards.py: draws the playing cards into revive/desktop/games/cards. All shapes are our own."""
from pathlib import Path
out = Path(__file__).resolve().parents[2] / "revive/desktop/games/cards"; out.mkdir(parents=True, exist_ok=True)
W, H = 200, 280
RED, INK = "#C8322B", "#12262D"
SUIT = {  # drawn in a box of 100 x 100
    "s": "M50 4C44 24 10 40 10 64c0 14 10 21 20 21 8 0 13-4 16-9-1 9-4 15-11 20h30c-7-5-10-11-11-20 3 5 8 9 16 9 10 0 20-7 20-21C90 40 56 24 50 4z",
    "h": "M50 94C44 76 8 58 8 32 8 17 18 8 30 8c9 0 16 5 20 14C54 13 61 8 70 8c12 0 22 9 22 24 0 26-36 44-42 62z",
    "c": "M50 5c-13 0-22 9-22 21 0 6 2 11 6 15-3-2-6-2-9-2C13 39 5 48 5 59s9 20 20 20c9 0 17-5 20-13 0 13-4 23-12 30h34c-8-7-12-17-12-30 3 8 11 13 20 13 11 0 20-9 20-20s-8-20-20-20c-3 0-6 0-9 2 4-4 6-9 6-15C72 14 63 5 50 5z",
    "d": "M50 3C42 22 28 38 12 50c16 12 30 28 38 47 8-19 22-35 38-47C72 38 58 22 50 3z",
}
RANK = "A 2 3 4 5 6 7 8 9 10 J Q K".split()
L, C, R = 62, 100, 138
def rows(*y): return y
PIPS = {  # columns and heights of the marks, the lower half is turned around
    1: [(C, 140)], 2: [(C, 62), (C, 218)], 3: [(C, 62), (C, 140), (C, 218)],
    4: [(L, 62), (R, 62), (L, 218), (R, 218)], 5: [(L, 62), (R, 62), (C, 140), (L, 218), (R, 218)],
    6: [(L, 62), (R, 62), (L, 140), (R, 140), (L, 218), (R, 218)],
    7: [(L, 62), (R, 62), (C, 101), (L, 140), (R, 140), (L, 218), (R, 218)],
    8: [(L, 62), (R, 62), (C, 101), (L, 140), (R, 140), (C, 179), (L, 218), (R, 218)],
    9: [(L, 58), (R, 58), (L, 112), (R, 112), (C, 140), (L, 168), (R, 168), (L, 222), (R, 222)],
    10: [(L, 58), (R, 58), (C, 85), (L, 112), (R, 112), (L, 168), (R, 168), (C, 195), (L, 222), (R, 222)],
}
def mark(s, x, y, size, turn=False):
    k = size / 100
    m = f"translate({x} {y}) " + ("rotate(180) " if turn else "") + f"scale({k:.3f}) translate(-50 -50)"
    return f'<path transform="{m}" d="{SUIT[s]}" fill="{RED if s in "hd" else INK}"/>'
def corner(s, r):
    col = RED if s in "hd" else INK
    spread = ' letter-spacing="-3"' if r == "10" else ""
    # Beside each other, so that both can be seen when the next card lies on top.
    return (f'<text x="22" y="41" text-anchor="middle" font-family="Figtree" font-weight="700" font-size="38" fill="{col}"{spread}>{r}</text>' + mark(s, 50 if r != "10" else 54, 28, 26))
def both(body): return f'<g>{body}</g><g transform="rotate(180 100 140)">{body}</g>'
def court(s, r):
    """The upper half of a figure; the lower one is the same, turned around."""
    red = s in "hd"
    robe, trim, dark = ("#C8322B", "#F0B440", "#7E1B1B") if red else ("#1C8496", "#F0B440", "#0C3D49")
    skin, hair = "#F3D3B3", {"J": "#A8602A", "Q": "#6E3A1C", "K": "#D9DDDD"}[r]
    p = [f'<path d="M42 140V124c4-20 22-30 40-33h36c18 3 36 13 40 33v16z" fill="{robe}"/>',             # shoulders
         f'<path d="M82 91l18 49 18-49z" fill="{trim}"/><path d="M89 91l11 36 11-36z" fill="#FBFBF7"/>',      # collar
         f'<path d="M42 140v-8h116v8z" fill="{dark}"/>',
         "".join(f'<circle cx="{x}" cy="136" r="2.600" fill="{trim}"/>' for x in range(50, 156, 12))]
    if r == "Q":
        p += [f'<path d="M73 62c-6 18-8 34-3 45h14V60zM127 62c6 18 8 34 3 45h-14V60z" fill="{hair}"/>']
    if r == "J":
        p += [f'<path d="M76 62c-3 12-2 22 3 28h42c5-6 6-16 3-28z" fill="{hair}"/>']
    if r == "K":
        p += [f'<path d="M76 62v18c2 20 12 32 24 36 12-4 22-16 24-36V62z" fill="{hair}"/>']
    p += [f'<path d="M80 54h40v20c0 13-9 22-20 22s-20-9-20-22z" fill="{skin}"/>']                       # face
    if r == "K":
        p += [f'<path d="M80 74c5 5 10 3 20 3s15 2 20-3v8c-2 15-11 22-20 24-9-2-18-9-20-24z" fill="{hair}"/>', '<path d="M93 85h14" stroke="#9C4B3C" stroke-width="2.500" stroke-linecap="round"/>']
    else:
        p += [f'<path d="M94 86c4 3 8 3 12 0" stroke="#B3402F" stroke-width="2.500" fill="none" stroke-linecap="round"/>']
    p += ['<circle cx="91" cy="68" r="2.400" fill="#12262D"/><circle cx="109" cy="68" r="2.400" fill="#12262D"/><path d="M100 68v9h-4" stroke="#C99A76" stroke-width="1.800" fill="none"/>']
    if r == "K":
        p += [f'<path d="M74 58l-6-34 17 14 15-20 15 20 17-14-6 34z" fill="{trim}" stroke="#A8741A" stroke-width="1.500"/><path d="M75 51h50v8H75z" fill="{dark}"/>',
              "".join(f'<circle cx="{x}" cy="{y}" r="3.400" fill="{robe}"/>' for x, y in ((68, 24), (100, 18), (132, 24)))]
    if r == "Q":
        p += [f'<path d="M78 60c0-14 8-22 22-22s22 8 22 22c-8-7-36-7-44 0z" fill="{hair}"/><path d="M78 48l-2-16 12 8 12-14 12 14 12-8-2 16c-12-6-32-6-44 0z" fill="{trim}" stroke="#A8741A" stroke-width="1.500"/><circle cx="100" cy="38" r="3.600" fill="{robe}"/>']
    if r == "J":
        p += [f'<path d="M74 58c-2-16 8-26 26-26 20 0 30 8 27 26-14-6-39-6-53 0z" fill="{robe}"/><path d="M73 60c14-8 40-8 54 0v-7c-14-7-40-7-54 0z" fill="{trim}"/><path d="M118 38c8-14 20-16 28-14-4 10-14 18-26 20z" fill="#FBFBF7" stroke="{dark}" stroke-width="1.500"/>']
    return both("".join(p))
def card(name, body, ground="#FCFDFB", edge="#8FA6AC"):
    (out / f"{name}.svg").write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}"><rect x="1.500" y="1.500" width="{W-3}" height="{H-3}" rx="13" fill="{ground}" stroke="{edge}" stroke-width="2.500"/>{body}</svg>\n')
for s in "shdc":
    for i, r in enumerate(RANK, 1):
        if i <= 10:
            size = 96 if i == 1 else 42
            body = "".join(mark(s, x, y, size, y > 140) for x, y in PIPS[i])
        else:
            body = f'<rect x="40" y="46" width="120" height="188" rx="4" fill="#EEF3F0" stroke="#B9C8C8" stroke-width="1.500"/>' + court(s, r)
        card(f"{s}{i}", body + both(corner(s, r)))
# The back: the heartbeat of the logo, on teal.
beat = "M20 {y}h38l8-16 12 34 12-44 12 40 8-14h70"
lines = "".join(f'<path d="{beat.format(y=y)}" fill="none" stroke="#8BEAF4" stroke-opacity="{o}" stroke-width="3" stroke-linejoin="round" stroke-linecap="round"/>' for y, o in ((60, .28), (100, .45), (140, 1), (180, .45), (220, .28)))
card("back", f'<rect x="11" y="11" width="178" height="258" rx="7" fill="#0F6474"/><rect x="11" y="11" width="178" height="129" rx="7" fill="#1A8496"/><rect x="11" y="11" width="178" height="258" rx="7" fill="none" stroke="#5CC3D2" stroke-width="2"/>{lines}')
for s in "shdc":  # an empty place that waits for a suit
    (out / f"place-{s}.svg").write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}"><rect x="2" y="2" width="{W-4}" height="{H-4}" rx="13" fill="#000" fill-opacity=".14" stroke="#fff" stroke-opacity=".32" stroke-width="3"/><path transform="translate(60 100) scale(.8)" d="{SUIT[s]}" fill="#fff" fill-opacity=".26"/></svg>\n')
(out / "place.svg").write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}"><rect x="2" y="2" width="{W-4}" height="{H-4}" rx="13" fill="#000" fill-opacity=".14" stroke="#fff" stroke-opacity=".32" stroke-width="3"/></svg>\n')
print(len(list(out.iterdir())), "pictures,", sum(p.stat().st_size for p in out.iterdir()) // 1024, "KB")
