#!/usr/bin/env python3
"""watch.py VM...: a window that shows running test PCs live, side by side. It only looks; close it whenever you like.
Run with: uv run -q --with pillow python tests/watch.py kit winbase"""
import json, os, socket, subprocess, sys, time
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
W, H, TOP = 960, 600, 34
names = sys.argv[1:]; base = Path.home() / ".cache/reviveos/vm"; tmp = Path(os.environ["XDG_RUNTIME_DIR"])
font = ImageFont.load_default(20); last = {}

def shot(n):
    f = tmp / f"revive-watch-{n}.ppm"
    try:
        with socket.socket(socket.AF_UNIX) as s:   # the QMP socket, so keys sent through the other one are not disturbed
            s.settimeout(2); s.connect(str(base / n / "qmp")); r = s.makefile("rw"); r.readline()
            for c in ({"execute": "qmp_capabilities"}, {"execute": "screendump", "arguments": {"filename": str(f)}}):
                r.write(json.dumps(c) + "\n"); r.flush()
                while not ({"return", "error"} & json.loads(r.readline()).keys()): pass
        im = Image.open(f).convert("RGB"); im.load(); im.thumbnail((W, H)); last[n] = im; return True
    except (OSError, ValueError): return False
    finally: f.unlink(missing_ok=True)

p = subprocess.Popen(["ffplay", "-loglevel", "error", "-f", "rawvideo", "-pixel_format", "rgb24", "-video_size", f"{W*len(names)}x{H+TOP}",
    "-framerate", "4", "-fflags", "nobuffer", "-flags", "low_delay", "-window_title", "ReviveOS test PCs, live", "-x", str(min(1600, 900*len(names))), "-i", "-"], stdin=subprocess.PIPE)
try:
    while p.poll() is None:
        t = time.time(); all = Image.new("RGB", (W*len(names), H+TOP), "#06141a"); d = ImageDraw.Draw(all)
        for i, n in enumerate(names):
            on = shot(n); d.text((i*W+12, 5), n if on else f"{n} (off)", font=font, fill="#7fe6f2" if on else "#8aa0a6")
            if n in last: im = last[n]; all.paste(im, (i*W + (W-im.width)//2, TOP + (H-im.height)//2))
        p.stdin.write(all.tobytes()); p.stdin.flush(); time.sleep(max(0, .25 - (time.time()-t)))
except BrokenPipeError: pass
