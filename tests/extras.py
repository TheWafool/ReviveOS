#!/usr/bin/env python3
"""extras.py [NAME...]: every package the installer offers must be in the catalog, be free software and have a finished
build. Without names it checks revive/src/extras.txt. Prints the download size of each package alone, without what it needs."""
import json, re, sys, urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
root = Path(__file__).resolve().parent.parent
shelf = [] if sys.argv[1:] else [a[0] for g in json.loads((root / "revive/desktop/shelf.json").read_text()) for a in g["apps"]]   # the store may show closed apps
names = sys.argv[1:] or [l.split("|")[0][2:].strip() for l in (root / "revive/src/extras.txt").read_text().splitlines() if l[:2] in ("+ ", "- ", "* ")]
have = {}
for l in open(Path.home() / ".cache/reviveos/out/packages.jsonl"):
    p = json.loads(l)
    if p["n"] in names or p["n"] in shelf: have[p["n"]] = p
def look(n):
    p = have.get(n)
    if n == "revive-desktop": return n, "our own", 0
    if not p: return n, "NOT IN THE CATALOG", 0
    if p["l"] and n not in names: return n, "closed, store only", 0
    if p["l"]: return n, "NOT FREE SOFTWARE", 0
    size = 0
    for path in p["p"]:
        try: t = urllib.request.urlopen(f"https://cache.nixos.org/{path.split('/')[3][:32]}.narinfo", timeout=20).read().decode()
        except OSError as e: return n, f"NO FINISHED BUILD ({e})", 0
        size += int(re.search(r"FileSize: (\d+)", t)[1])
    return n, "ok", size
with ThreadPoolExecutor(16) as ex: r = list(ex.map(look, dict.fromkeys(names + shelf)))
for n, s, size in r: print(f"{n:34} {s:28} {size / 1e6:8.1f} MB")
bad = [n for n, s, _ in r if s not in ("ok", "our own", "closed, store only")]; print("BAD: " + " ".join(bad) if bad else f"All {len(r)} are fine."); sys.exit(bool(bad))
