#!/usr/bin/env python3
"""music.py: draws the music player's record, radio tower, play button and icon."""
from pathlib import Path
root = Path(__file__).resolve().parents[2] / "revive/desktop/music"
def save(name, size, body): (root / name).write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {size} {size}">{body}</svg>\n')
def grad(id, *stops, x2=0, y2=1): return f'<linearGradient id="{id}" x1="0" y1="0" x2="{x2}" y2="{y2}">' + "".join(f'<stop offset="{o}" stop-color="{c}" stop-opacity="{a}"/>' for o, c, a in stops) + "</linearGradient>"
# Light falls on a record as two narrow wedges across the grooves.
record = '<circle cx="50" cy="50" r="46" fill="#11181B" stroke="#000" stroke-width="1.500"/>' + "".join(f'<circle cx="50" cy="50" r="{r}" fill="none" stroke="#fff" stroke-opacity="{o}" stroke-width=".8"/>' for r, o in ((42, .10), (38, .07), (34, .10), (30, .07), (26, .10), (22, .07))) + \
    '<g fill="#fff" fill-opacity=".16"><path d="M50 50L20 15A46 46 0 0 1 36 6z"/><path d="M50 50L80 85A46 46 0 0 1 64 94z"/></g><circle cx="50" cy="50" r="16" fill="#E9D9A8"/><circle cx="50" cy="50" r="16" fill="none" stroke="#000" stroke-opacity=".35"/><path d="M40 45h20M43 56h14" stroke="#7A5A28" stroke-width="2"/><circle cx="50" cy="50" r="2.600" fill="#11181B"/>'
save("record.svg", 100, record)
save("tower.svg", 100, '<g fill="none" stroke="#fff" stroke-width="5" stroke-linecap="round" stroke-linejoin="round"><path d="M50 40L31 88M50 40L69 88M38 70L64 76M62 70L36 76M42 58h16"/><path d="M34 47a20 20 0 0 1 0-28M66 47a20 20 0 0 0 0-28M22 57a34 34 0 0 1 0-48M78 57a34 34 0 0 0 0-48" stroke-opacity=".75"/></g><circle cx="50" cy="33" r="7" fill="#fff"/>')
heart = "M50 86C20 62 10 48 10 34a20 20 0 0 1 40-6a20 20 0 0 1 40 6C90 48 80 62 50 86z"
save("heart.svg", 100, f'<path d="{heart}" fill="none" stroke="#D5E4E8" stroke-width="7" stroke-linejoin="round"/>')
save("heart-on.svg", 100, f'<path d="{heart}" fill="#F27C74" stroke="#F27C74" stroke-width="7" stroke-linejoin="round"/>')
def ball(name, sign, top, mid, foot):
    save(name, 100, f'<defs><radialGradient id="g" cx=".5" cy="1" r="1"><stop offset="0" stop-color="{top}"/><stop offset=".5" stop-color="{mid}"/><stop offset="1" stop-color="{foot}"/></radialGradient>{grad("s", (0, "#fff", .85), (1, "#fff", .1))}{grad("r", (0, "#F4FBFC", 1), (.5, "#8FA9B0", 1), (1, "#DCE9EC", 1))}</defs>'
        f'<circle cx="50" cy="50" r="49" fill="#021217"/><circle cx="50" cy="50" r="46.500" fill="url(#r)"/><circle cx="50" cy="50" r="41" fill="#021217"/><circle cx="50" cy="50" r="39.500" fill="url(#g)"/>{sign}<path d="M50 13a37 37 0 0 1 36 32C74 53 26 53 14 45A37 37 0 0 1 50 13z" fill="url(#s)" fill-opacity=".62"/>')
play = '<path d="M40 30.500L71 50L40 69.500z" fill="#fff" stroke="#fff" stroke-width="4" stroke-linejoin="round"/>'
pause = '<path d="M41 32v36M59 32v36" stroke="#fff" stroke-width="10" stroke-linecap="round"/>'
for name, sign in (("play", play), ("pause", pause)):
    ball(f"{name}.svg", sign, "#5FE0EC", "#1590A4", "#084A58"); ball(f"{name}-lit.svg", sign, "#C6FBFF", "#2BBFD3", "#0E7386")
(root / "icons/hicolor/scalable/apps/revive-music.svg").write_text('<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64"><defs>' + grad("t", (0, "#F7C873", 1), (1, "#B4581C", 1)) + grad("l", (0, "#fff", .55), (1, "#fff", .08)) + '</defs>'
    f'<g transform="translate(23 11) scale(.4)">{record}</g><rect x="4" y="8" width="42" height="48" rx="3" fill="url(#t)" stroke="#5E2C0C" stroke-width="1.500"/>'
    '<g fill="#fff" stroke="#5E2C0C" stroke-width="1.200" stroke-linejoin="round"><path d="M18 21L35 17v22.500a5.500 4.500 0 1 1-3.500-4.200V24.500L21.500 27v16.500a5.500 4.500 0 1 1-3.500-4.200z"/></g><path d="M5.500 11a1.500 1.500 0 0 1 1.500-1.500h36a1.500 1.500 0 0 1 1.500 1.500v15C34 32 18 33 5.500 38z" fill="url(#l)" fill-opacity=".5"/></svg>\n')
print("music art done")
