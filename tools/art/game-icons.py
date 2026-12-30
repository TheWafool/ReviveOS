#!/usr/bin/env python3
"""game-icons.py: draws the games' icons from the same shapes as the games themselves."""
import re, sys
from pathlib import Path
here = Path(__file__).resolve().parent; sys.path.insert(0, str(here))
root = here.parents[1] / "revive/desktop/games"; out = root / "icons/hicolor/scalable/apps"; out.mkdir(parents=True, exist_ok=True)
SUIT = dict(re.findall(r'"([shcd])": "(M[^"]+)"', (here / "cards.py").read_text()))
def inner(path): return re.search(r"<svg[^>]*>(.*)</svg>", (root / path).read_text(), re.S)[1]
def icon(name, body, top="#4FC3D3", foot="#0E5F70"):
    (out / f"revive-{name}.svg").write_text(f'''<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64"><defs><linearGradient id="t" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{top}"/><stop offset="1" stop-color="{foot}"/></linearGradient><linearGradient id="l" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".55"/><stop offset="1" stop-color="#fff" stop-opacity=".08"/></linearGradient></defs>
<rect x="4" y="6" width="56" height="56" rx="11" fill="#021217" fill-opacity=".35"/><rect x="4" y="4" width="56" height="56" rx="11" fill="url(#t)" stroke="#06323C" stroke-width="1.500"/>
{body}<path d="M6 15a9 9 0 0 1 9-9h34a9 9 0 0 1 9 9v13C42 28 22 30 6 36z" fill="url(#l)" fill-opacity=".45"/></svg>\n''')
def small(x, y, turn, suit=None, scale=1.0, back=False):
    red = suit in ("h", "d")
    face = '<rect x="-13" y="-18" width="26" height="36" rx="3" fill="#0F6474" stroke="#fff" stroke-width="2"/><path d="M-9 0h5l2-5 3 10 3-8 1 3h4" stroke="#8BEAF4" stroke-width="1.800" fill="none"/>' if back else \
        f'<rect x="-13" y="-18" width="26" height="36" rx="3" fill="#FCFDFB" stroke="#40606A" stroke-width="1"/><path transform="translate(-9 -9) scale(.18)" d="{SUIT[suit]}" fill="{"#C8322B" if red else "#12262D"}"/>'
    return f'<g transform="translate({x} {y}) rotate({turn}) scale({scale})">{face}</g>'
felt = dict(top="#3FA894", foot="#0A463F")
icon("mines", f'<g transform="translate(12 13) scale(1.250)">{inner("mine.svg")}</g>', "#E3EEF0", "#A9C2C7")
icon("solitaire", small(25, 34, -14, "h") + small(38, 32, 10, "s"), **felt)
icon("freecell", "".join(small(x, y, 0, s, .58) for x, y, s in ((22, 20, "s"), (42, 20, "h"), (22, 44, "d"), (42, 44, "c"))), **felt)
icon("spider", small(21, 35, -24, back=True) + small(32, 32, 0, back=True) + small(43, 35, 24, "s"), **felt)
icon("hearts", f'<path transform="translate(12 14) scale(.4)" d="{SUIT["h"]}" fill="#E0493E" stroke="#fff" stroke-width="6" stroke-linejoin="round"/>', "#E8F2F3", "#A3C3C9")
icon("chess", f'<g transform="translate(9 9) scale(.460)">{inner("chess/wn.svg")}</g>')
icon("pinball", '<g stroke-linecap="round"><path d="M13 43L29 51" stroke="#8E1C30" stroke-width="9"/><path d="M13 42L29 50" stroke="#F4FAFB" stroke-width="6"/><path d="M51 43L35 51" stroke="#8E1C30" stroke-width="9"/><path d="M51 42L35 50" stroke="#F4FAFB" stroke-width="6"/></g><g transform="translate(18 10) scale(1.350)">' + inner("pinball/ball.svg") + '</g>', "#E8596B", "#6E1638")
icon("blackjack", small(24, 34, -12, "h") + small(39, 32, 12, "c") + '<g transform="translate(45 45)"><circle r="10" fill="#23303A" stroke="#fff" stroke-width="3" stroke-dasharray="5.200 2.650"/><circle r="5" fill="none" stroke="#fff" stroke-width="1.200"/></g>', "#E8596B", "#6E1638")
chip = lambda x, y, c: f'<ellipse cx="{x}" cy="{y + 4}" rx="13" ry="6.500" fill="#04141A" fill-opacity=".55"/><path d="M{x - 13} {y}v3.500a13 6.500 0 0 0 26 0V{y}z" fill="{c}"/><path d="M{x - 9} {y + 4.500}v3M{x} {y + 6.500}v3.500M{x + 9} {y + 4.500}v3" stroke="#fff" stroke-width="3"/><ellipse cx="{x}" cy="{y}" rx="13" ry="6.500" fill="{c}" stroke="#fff" stroke-width="1.500"/><ellipse cx="{x}" cy="{y}" rx="7" ry="3.300" fill="none" stroke="#fff" stroke-opacity=".7"/>'
icon("poker", "".join(chip(22, y, "#C23B3B") for y in (47, 41, 35, 29)) + "".join(chip(43, y, "#23303A") for y in (47, 41)) + small(43, 24, 14, "s", .62), **felt)
print(len(list(out.iterdir())), "icons")
