#!/usr/bin/env python3
"""mouse.py VM STEP...: moves the mouse of a test PC. Steps: X,Y (go there), down, up, right, wait.
Needs flat pointer speed in the test PC. Starts from the top left corner."""
import socket, sys, time
from pathlib import Path
s = socket.socket(socket.AF_UNIX); s.connect(str(Path.home() / ".cache/reviveos/vm" / sys.argv[1] / "mon"))
def say(t):
    s.sendall((t + "\n").encode()); time.sleep(0.012)
    try: s.recv(65536, socket.MSG_DONTWAIT)             # its answers would fill up and block it
    except BlockingIOError: pass
for _ in range(30): say("mouse_move -100 -100")
x = y = 0
for a in sys.argv[2:]:
    if a == "wait": time.sleep(0.6)
    elif a in ("down", "up", "right"): say("mouse_button " + {"down": "1", "up": "0", "right": "2"}[a]); time.sleep(0.15)
    else:
        tx, ty = map(int, a.split(","))
        while (x, y) != (tx, ty):
            dx, dy = max(-20, min(20, tx - x)), max(-20, min(20, ty - y)); say(f"mouse_move {dx} {dy}"); x += dx; y += dy
        time.sleep(0.1)
