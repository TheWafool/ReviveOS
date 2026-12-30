#!/usr/bin/env python3
"""mouse.py VM STEP...: uses the mouse of a test PC (1280x800). Steps: X,Y (go there), click, right,
down, up (for dragging), rdown, rup (the same with the right button), wait."""
import json, socket, sys, time
from pathlib import Path
s = socket.socket(socket.AF_UNIX); s.connect(str(Path.home() / ".cache/reviveos/vm" / sys.argv[1] / "qmp")); f = s.makefile("rw")
def ask(command, **args):
    f.write(json.dumps({"execute": command, "arguments": args}) + "\n"); f.flush()
    while True:
        r = json.loads(f.readline())
        if "error" in r: sys.exit(r["error"]["desc"])
        if "return" in r: return
f.readline(); ask("qmp_capabilities")
x = y = 0
def go(tx, ty):
    global x, y
    for i in range(1, 13):                                  # on the way, as a hand would
        at = (x + (tx - x) * i / 12, y + (ty - y) * i / 12)
        ask("input-send-event", events=[{"type": "abs", "data": {"axis": a, "value": round(v * 32767 / m)}} for a, v, m in zip("xy", at, (1280, 800))]); time.sleep(0.016)
    x, y = tx, ty
def button(name, down):
    ask("input-send-event", events=[{"type": "btn", "data": {"button": name, "down": down}}]); time.sleep(0.08)
for a in sys.argv[2:]:
    if a == "wait": time.sleep(0.6)
    elif a in ("down", "up"): button("left", a == "down")
    elif a in ("rdown", "rup"): button("right", a == "rdown")
    elif a in ("click", "right"): button("left" if a == "click" else a, True); button("left" if a == "click" else a, False); time.sleep(0.15)
    else: go(*map(int, a.split(",")))
