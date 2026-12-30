#!/usr/bin/env python3
"""kit-ai.py STICK_FOLDER: starts the AI helper from a copy of the stick on this PC twice, without logging in,
and looks for anything it leaves behind."""
import os, pty, re, select, shutil, subprocess, sys, tempfile, time
from pathlib import Path
src = Path(sys.argv[1]); t = Path(tempfile.mkdtemp(prefix="kit-ai-")); home = t / "home"; home.mkdir()
kit = t / "stick/revive-kit"; (kit / "ai").mkdir(parents=True)
shutil.copy(src / "revive-kit/revive", kit / "revive"); os.symlink(src / "revive-kit/ai/claude-linux", kit / "ai/claude-linux")
env = {"HOME": str(home), "TERM": "xterm-256color", "PATH": "/usr/bin:/bin", "LANG": "C.UTF-8", "XDG_RUNTIME_DIR": os.environ["XDG_RUNTIME_DIR"], "REVIVE_PLAIN": "1"}
ram = lambda: sorted(p.name for d in ("/dev/shm", env["XDG_RUNTIME_DIR"]) for p in Path(d).iterdir() if "revive" in p.name)
plain = lambda b: re.sub(r"\x1b\[[0-9;?>=]*[a-zA-Z]|\x1b[()][A-Z0-9]|\x1b\][^\x07]*\x07", " ", b.decode(errors="replace"))
def run(name, answers, seconds, kill=0):
    pid, fd = pty.fork()
    if pid == 0:
        os.chdir(home); os.execve(kit / "revive", ["revive", "kit", "ai"], env)
    buf, todo, end, inside = b"", list(answers), time.time() + seconds, None
    while time.time() < end:
        if select.select([fd], [], [], .2)[0]:
            try: buf += os.read(fd, 65536)
            except OSError: break
        text = plain(buf)
        if todo and todo[0][0] in text.lower().replace("\n", " ")[run.seen:]:
            run.seen = len(text); os.write(fd, todo.pop(0)[1].encode()); time.sleep(.3)
        if inside is None and not todo and ram() and re.search(r"(?i)theme|welcome|log ?in|select", text[run.seen:]):
            inside = ram(); print(f"{name}: Claude Code is up, memory folder {inside}"); time.sleep(1)
            if kill: os.kill(pid, kill); os.close(fd); time.sleep(4); break
            for _ in range(4): os.write(fd, b"\x03"); time.sleep(.4)
    run.seen = 0
    try: os.waitpid(pid, os.WNOHANG)
    except ChildProcessError: pass
    if inside is None: print(plain(buf)[-900:])
    print(f"{name}: left in memory {ram()}, in home {[str(p.relative_to(home)) for p in home.rglob('*')][:20]}, on stick {[p.name for p in kit.iterdir()]}")
run.seen = 0
run("first", [("new password", "correct horse\n"), ("same again", "correct horse\n")], 25)
run("again", [("password of", "wrong\n"), ("password of", "correct horse\n")], 25)
run("closed", [("password of", "correct horse\n")], 25, kill=15)
run("killed", [("password of", "correct horse\n")], 25, kill=9)
v = (kit / "private.vault").read_bytes() if (kit / "private.vault").exists() else b""
print("vault:", len(v), "bytes, readable words in it:", [w for w in (b"hasCompleted", b"projects", b"claude", b"CLAUDE") if w in v]); shutil.rmtree(t)
