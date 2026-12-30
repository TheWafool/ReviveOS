#!/usr/bin/env python3
"""offline.py home|server DIR [--size]: puts every package an offline ISO needs into DIR, as cache.nixos.org has them.

Reads base.json and packages.jsonl from ~/.cache/reviveos/out and the groups from extras.txt. What is ticked
at first there comes along, and what NAMES below adds. Downloads are kept in ~/.cache/reviveos/mirror."""
import hashlib, json, os, re, sys, urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

top = Path(__file__).resolve().parent.parent
out = Path.home() / ".cache/reviveos/out"; keep = Path.home() / ".cache/reviveos/mirror"
# Not ticked at first, but worth having when there is no internet.
MORE = {"home": ["libreoffice-qt", "vlc", "keepassxc", "git", "python3"],
        "server": ["docker", "podman", "caddy", "postgresql", "mariadb", "valkey", "samba", "forgejo", "tailscale", "restic", "borgbackup", "rclone", "git", "python3", "neovim"]}

def get(name):
    path = keep / name
    if not path.exists():
        with urllib.request.urlopen("https://cache.nixos.org/" + name, timeout=60) as r:
            new = path.with_name(f"{path.name}.{os.getpid()}.new"); path.parent.mkdir(parents=True, exist_ok=True)
            with open(new, "wb") as f:
                while d := r.read(1 << 20): f.write(d)
            os.replace(new, path)
    return path

def offered(edition):
    use = True
    for l in (top / "revive/src/extras.txt").read_text().splitlines():
        if l.startswith("="): use = "|" not in l or l.split("|")[1].strip() == edition
        elif use and l[:2] in ("+ ", "- "):
            name = l[2:].split("|")[0].strip()
            if l[0] == "+" or name in MORE[edition]: yield name

def main():
    edition, to = sys.argv[1], Path(sys.argv[2])
    base = json.loads((out / "base.json").read_text()); names = set(offered(edition)); b = base["base"]
    want = [b[k] for k in ("systemd", "kernel", "modules", "firmware", "glibc", "tzdata", "cacert")] + b["packages"]
    if "revive-desktop" in names: want += base["desktop"]
    own = {n for n in names if n.startswith("revive-")}; found = set()
    for l in open(out / "packages.jsonl"):
        n = l.split('"', 4)[3]
        if n in names: want += json.loads(l)["p"]; found.add(n)
    if missing := names - own - found: sys.exit(f"not in the package list: {missing}")
    seen, todo, total, files = set(), {os.path.basename(p) for p in want}, 0, []
    with ThreadPoolExecutor(32) as pool:
        while todo:
            seen |= todo; more = set()
            for info in pool.map(lambda n: get(n[:32] + ".narinfo").read_text(), sorted(todo)):
                f = dict(l.split(": ", 1) for l in info.splitlines() if ": " in l)
                files.append((f["URL"], f["FileHash"], int(f["FileSize"]))); total += int(f["FileSize"])
                more |= set(f.get("References", "").split())
            todo = more - seen
        print(f"{edition}: {len(names)} chosen, {len(seen)} packages, {total / 1e9:.2f} GB")
        if "--size" in sys.argv: return
        def fetch(x):
            url, want, size = x
            if not re.fullmatch(r"nar/[a-z0-9.]+", url): sys.exit(f"strange address {url}")
            p = get(url)
            if p.stat().st_size != size: p.unlink(); sys.exit(f"{url} is damaged, run this again")
            return p
        paths = list(pool.map(fetch, files))
    new = to.with_name(to.name + ".new"); os.system(f"rm -rf '{new}'"); (new / "nar").mkdir(parents=True)
    for n in seen: os.link(keep / (n[:32] + ".narinfo"), new / (n[:32] + ".narinfo"))
    for p in set(paths): os.link(p, new / "nar" / p.name)
    (new / "edition").write_text(edition)
    os.system(f"rm -rf '{to}'"); new.rename(to)

main()
