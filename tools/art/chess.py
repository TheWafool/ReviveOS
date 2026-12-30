#!/usr/bin/env python3
"""chess.py: draws the chess pieces into revive/desktop/games/chess. All shapes are our own."""
from pathlib import Path
out = Path(__file__).resolve().parents[2] / "revive/desktop/games/chess"; out.mkdir(parents=True, exist_ok=True)
BASE = "M20 92c0-7 5-10 11-12h38c6 2 11 5 11 12z"
SHAPE = {  # silhouettes in a box of 100 x 100, then lines on top
    "p": (["M37 80c1-12 7-18 8-31h10c1 13 7 19 8 31z", "M34 49c0-4 5-6 16-6s16 2 16 6-5 5-16 5-16-1-16-5z", "M50 14a15.500 15.500 0 1 1 0 31 15.500 15.500 0 0 1 0-31z", BASE], ""),
    "r": (["M34 80l3-40h26l3 40z", "M27 14h11v8h7v-8h10v8h7v-8h11v18c0 6-5 8-9 9H36c-4-1-9-3-9-9z", BASE], "M36 41h28M35 72h30"),
    "n": (["M31 80c-1-17 17-21 17-36-5 5-10 6-15 11-5 4-13 1-14-6-1-5 2-9 5-14 5-9 10-14 18-19l1-10 10 8c20 5 29 25 25 66z", BASE], "M58 20c12 9 15 27 12 48"),
    "b": (["M37 80c2-9 6-13 6-24h14c0 11 4 15 6 24z", "M33 55c0-4 5-5 17-5s17 1 17 5-5 5-17 5-17-1-17-5z", "M50 14c10 7 18 16 18 27 0 7-7 11-18 11s-18-4-18-11c0-11 8-20 18-27z", "M50 5a5.500 5.500 0 1 1 0 11 5.500 5.500 0 0 1 0-11z", BASE], "M54 34l8-10"),
    "q": (["M33 80c0-9 2-13-2-26L18 28l17 13 4-22 11 20 11-20 4 22 17-13-13 26c-4 13-2 17-2 26z", "M16 20a5 5 0 1 1 0 10 5 5 0 0 1 0-10zM38 10a5 5 0 1 1 0 10 5 5 0 0 1 0-10zM62 10a5 5 0 1 1 0 10 5 5 0 0 1 0-10zM84 20a5 5 0 1 1 0 10 5 5 0 0 1 0-10z", BASE], "M32 60c12-4 24-4 36 0M33 70c11-3 23-3 34 0"),
    "k": (["M33 80c0-7 1-11-3-17-7-7-13-13-10-22 3-10 16-13 30-3 14-10 27-7 30 3 3 9-3 15-10 22-4 6-3 10-3 17z", "M50 26c5 4 7 9 0 16-7-7-5-12 0-16z", "M46.500 4h7v6h6v7h-6v9h-7v-9h-6v-7h6z", BASE], "M32 64c12-4 24-4 36 0M33 72c11-3 23-3 34 0"),
}
LOOK = {"w": ("#FFFFFF", "#C9DADD", "#12303A", "#12303A"), "b": ("#3E5A63", "#14272E", "#05141A", "#B9D3D8")}
for side, (top, foot, edge, line) in LOOK.items():
    for kind, (parts, lines) in SHAPE.items():
        body = "".join(f'<path d="{d}"/>' for d in parts)
        eye = f'<circle cx="41" cy="33" r="2.800" fill="{line}"/>' if kind == "n" else ""
        (out / f"{side}{kind}.svg").write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{top}"/><stop offset="1" stop-color="{foot}"/></linearGradient></defs><g fill="url(#g)" stroke="{edge}" stroke-width="3.500" stroke-linejoin="round">{body}</g><path d="{lines or "M0 0"}" fill="none" stroke="{line}" stroke-width="2.800" stroke-linecap="round"/>{eye}</svg>\n')
print(len(list(out.iterdir())), "pictures")
