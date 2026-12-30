#!/usr/bin/env python3
"""small.py: draws the icons and buttons of the small apps (calculator, recorder, paint)."""
from pathlib import Path
from music import ball, grad, root as music
out = music.parent / "small"; icons = out / "icons/hicolor/scalable/apps"
dot = '<circle cx="50" cy="50" r="15" fill="#fff"/>'; square = '<rect x="36" y="36" width="28" height="28" rx="4" fill="#fff"/>'
for name, sign in (("record", dot), ("stop", square)):
    ball(f"../small/{name}.svg", sign, "#FF9C8E", "#CE2F2A", "#6E1210"); ball(f"../small/{name}-lit.svg", sign, "#FFD2C9", "#EE4A3F", "#92201B")
def icon(name, body): (icons / f"revive-{name}.svg").write_text(f'<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64">{body}</svg>\n')
def glass(x, y, w, h, r, o=.5): return f'<path d="M{x + 1.5} {y + r}a{r - 1.5} {r - 1.5} 0 0 1 {r - 1.5}-{r - 1.5}h{w - 2 * r}a{r - 1.5} {r - 1.5} 0 0 1 {r - 1.5} {r - 1.5}v{h * .3}Q{x + w / 2} {y + h * .42} {x + 1.5} {y + h * .56}z" fill="url(#l)" fill-opacity="{o}"/>'
light = grad("l", (0, "#fff", .7), (1, "#fff", .1))
key = lambda x, y, c: f'<rect x="{x}" y="{y}" width="8" height="7" rx="1.500" fill="{c}" stroke="#021217" stroke-opacity=".5" stroke-width=".8"/>'
icon("calculator", f'<defs>{grad("t", (0, "#5E8894", 1), (1, "#1B3F4A", 1))}{light}</defs><rect x="11" y="4" width="42" height="56" rx="5" fill="url(#t)" stroke="#08222A" stroke-width="1.500"/><rect x="16" y="9" width="32" height="13" rx="2" fill="#E6F6DF" stroke="#08222A"/><path d="M30 19v-7l-3 2M36 14q0-2 2.500-2t2.500 2q0 1.500-5 5h5" stroke="#23441F" stroke-width="1.600" fill="none"/>'
     + "".join(key(16.5 + c * 11.5, 27 + r * 10, "#F2B66D" if (r, c) == (2, 2) else "#EAF3F5" if c < 2 or r else "#BFD9DF") for r in range(3) for c in range(3)) + glass(11, 4, 42, 56, 5, .4))
icon("recorder", f'<defs>{grad("t", (0, "#F4F8F9", 1), (.5, "#A9BCC2", 1), (1, "#6C858D", 1), x2=1, y2=0)}{grad("b", (0, "#4A6972", 1), (1, "#14313A", 1))}{light}</defs><path d="M14 27a18 18 0 0 0 36 0" fill="none" stroke="#14313A" stroke-width="5" stroke-linecap="round"/><path d="M14 27a18 18 0 0 0 36 0" fill="none" stroke="#A9BCC2" stroke-width="2.500" stroke-linecap="round"/><path d="M32 45v10" stroke="#14313A" stroke-width="6"/><path d="M32 45v10" stroke="#A9BCC2" stroke-width="3"/><rect x="18" y="54" width="28" height="6" rx="3" fill="url(#b)" stroke="#08222A"/><rect x="22" y="3" width="20" height="37" rx="10" fill="url(#t)" stroke="#08222A" stroke-width="1.500"/>'
     '<path d="M23 13h18M23 18h18M23 23h18M28 5v22M32 4v23M36 5v22" stroke="#08222A" stroke-opacity=".45"/><path d="M22 27h20v3a10 10 0 0 1-20 0z" fill="#CE2F2A" stroke="#08222A" stroke-width="1.200"/><path d="M25 12a7 7 0 0 1 5-6v32a8 8 0 0 1-5-7z" fill="#fff" fill-opacity=".45"/>')
icon("paint", f'<defs>{grad("w", (0, "#E9B877", 1), (1, "#A8692F", 1))}{light}</defs><path d="M31 8C14 8 4 19 4 32s11 23 24 23c6 0 7-4 5-8-2-5 1-8 6-8h9c7 0 12-4 12-11C60 16 48 8 31 8z" fill="url(#w)" stroke="#5E3513" stroke-width="1.500"/><g stroke="#021217" stroke-opacity=".35"><circle cx="17" cy="25" r="5" fill="#CE2F2A"/><circle cx="29" cy="17" r="5" fill="#F2C230"/><circle cx="43" cy="19" r="5" fill="#3E9B4F"/><circle cx="14" cy="38" r="5" fill="#2A78C4"/><circle cx="51" cy="29" r="4.500" fill="#fff"/></g>'
     '<path d="M58 6L37 36" stroke="#3A2210" stroke-width="5" stroke-linecap="round"/><path d="M58 6L40 32" stroke="#D9843B" stroke-width="3" stroke-linecap="round"/><path d="M41 30l-4 6" stroke="#C7D5D9" stroke-width="5"/><path d="M38 33c-5 1-6 6-10 9 6 2 13 0 13-6z" fill="#2BBFD3" stroke="#0E5F70"/>')
print("small art done")
