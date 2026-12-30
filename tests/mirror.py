#!/usr/bin/env python3
"""mirror.py: keeps what test PCs download, so the next test does not fetch it again.
Serves cache.nixos.org on 127.0.0.1:8098. In a test PC: `mirror = http://10.0.2.2:8098`."""
import http.server, os, re, shutil, tempfile, urllib.error, urllib.request
from pathlib import Path
keep = Path.home() / ".cache/reviveos/mirror"; (keep / "nar").mkdir(parents=True, exist_ok=True)

class Mirror(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def do_GET(self):
        name = self.path.lstrip("/")
        if not re.fullmatch(r"[a-z0-9]{32}\.narinfo|nar/[a-z0-9.]+|nix-cache-info", name): return self.send_error(404)
        path = keep / name
        if path.exists():
            self.send_response(200); self.send_header("Content-Length", path.stat().st_size); self.end_headers()
            with open(path, "rb") as f: shutil.copyfileobj(f, self.wfile)
            return
        try: r = urllib.request.urlopen("https://cache.nixos.org/" + name, timeout=30)
        except urllib.error.HTTPError as e: return self.send_error(e.code)
        except OSError: return self.send_error(502)
        size = r.headers["Content-Length"]
        self.send_response(200)
        if size: self.send_header("Content-Length", size)
        self.end_headers()
        fd, tmp = tempfile.mkstemp(dir=keep); done = 0
        try:
            with os.fdopen(fd, "wb") as f:
                while d := r.read(1 << 16): f.write(d); done += len(d); self.wfile.write(d)
            if not size or done == int(size): os.replace(tmp, path)
        finally:
            if os.path.exists(tmp): os.unlink(tmp)

http.server.ThreadingHTTPServer(("127.0.0.1", 8098), Mirror).serve_forever()
