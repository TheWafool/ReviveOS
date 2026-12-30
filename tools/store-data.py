#!/usr/bin/env python3
"""store-data.py OUT_DIR: makes OUT_DIR/store.jsonl, what the app store shows about a package: name, description,
pictures and ratings. Texts and pictures come from Flathub's app list, ratings from odrs.gnome.org (KDE's and GNOME's
stores use the same two). An app is only taken when its homepage, or name and description, agree with ours."""
import concurrent.futures as cf, gzip, json, os, re, subprocess, sys, tempfile, time, urllib.request, urllib.error
import xml.etree.ElementTree as ET
from collections import defaultdict
from pathlib import Path

out = Path(sys.argv[1]); keep = out / "store-src"; keep.mkdir(exist_ok=True)
nixpkgs = os.environ.get("NIXPKGS", str(Path.home() / ".cache/reviveos/nixpkgs"))
LANG = "{http://www.w3.org/XML/1998/namespace}lang"
SETS = {"kdePackages", "libsForQt5", "qt6Packages", "gnome", "xfce", "mate", "pantheon", "cinnamon", "lomiri", "thunderbirdPackages"}
GROUPS = [  # first one that fits wins: (our group, Flathub's categories)
    ("games", {"Game"}), ("office", {"Office"}), ("dev", {"Development"}),
    ("pictures", {"Graphics", "Photography"}), ("media", {"AudioVideo", "Audio", "Video", "Player", "Recorder"}),
    ("learn", {"Education", "Science", "Math"}), ("internet", {"Network"}), ("tools", {"Utility", "System", "Settings"})]


def get(url, name, days=3):
    f = keep / name
    if not f.exists() or time.time() - f.stat().st_mtime > days * 86400:
        with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "store-data/1"}), timeout=120) as r:
            f.write_bytes(r.read())
    return f.read_bytes()


RATED = {"org.mozilla.thunderbird_esr": "org.mozilla.Thunderbird"}   # rated under another name
SKIP = {"com.todoist.Todoist", "io.kapsa.drive"}   # ours is a different program with the same name
# Same app, other name with us. Several packages may share a page.
NAMES = {"org.mozilla.firefox": ["firefox"], "org.mozilla.thunderbird_esr": ["thunderbirdPackages.thunderbird-esr"], "org.libreoffice.LibreOffice": ["libreoffice-qt"],
         "dev.zed.Zed": ["zed-editor"], "org.godotengine.Godot": ["godot_4"], "im.riot.Riot": ["element-desktop"], "com.discordapp.Discord": ["discord"]}


def plain(s): return re.sub(r"[^a-z0-9]", "", (s or "").lower())
def text(e): return " ".join("".join(e.itertext()).split()) if e is not None else ""
def own(c, tag): return next((e for e in c.findall(tag) if e.get(LANG) is None), None)


def place(url):
    """The part of an address that tells projects apart."""
    m = re.match(r"https?://(?:www\.)?([^/?#]+)([^?#]*)", url or "")
    if not m: return None
    host, path = m[1].lower(), [p.lower().removesuffix(".git") for p in m[2].split("/") if p]
    shared = {"github.com": 2, "gitlab.com": 2, "codeberg.org": 2, "sourceforge.net": 2, "gitlab.gnome.org": 2, "invent.kde.org": 2,
              "apps.kde.org": 1, "kde.org": 2, "wiki.gnome.org": 2, "apps.gnome.org": 1, "launchpad.net": 1, "git.sr.ht": 2, "sr.ht": 2, "flathub.org": 9}
    if m2 := re.fullmatch(r"([^.]+)\.(github|gitlab)\.io", host): return f"{m2[2]}.com/{m2[1]}/{path[0] if path else m2[1]}"
    n = shared.get(host, 0)
    return None if len(path) < n else "/".join([host, *path[:n]])


def body(c):
    """The description as short paragraphs. Points of a list start with a bullet."""
    d = own(c, "description"); lines = []
    for e in d if d is not None else []:
        if e.get(LANG): continue
        if e.tag == "p": lines.append(text(e))
        elif e.tag in ("ul", "ol"): lines += ["\u2022 " + text(li) for li in e if li.get(LANG) is None]
    return [l for l in lines if l][:40]


comps = [c for c in ET.fromstring(gzip.decompress(get("https://dl.flathub.org/repo/appstream/x86_64/appstream.xml.gz", "flathub.xml.gz"))).findall("component")
         if c.get("type") in ("desktop-application", "desktop") and c.findtext("id") not in SKIP]
stars = json.loads(get("https://odrs.gnome.org/1.0/reviews/api/ratings", "odrs.json"))
# The same app is there under several spellings of its name.
rated = defaultdict(lambda: ([0] * 5, []))
for k, v in stars.items():
    sums, ids = rated[k.lower().removesuffix(".desktop")]; ids.append((v.get("total", 0), k))
    for j in range(5): sums[j] += v.get(f"star{j + 1}", 0)
pkgs, by = {}, defaultdict(set)
for line in open(out / "packages.jsonl"):
    p = json.loads(line); head, _, last = p["n"].rpartition(".")
    if head and head not in SETS: continue
    pkgs[p["n"]] = p; by[plain(last)].add(p["n"])
    if p["m"]: by[plain(p["m"])].add(p["n"])

cands = {}
for c in comps:
    i = c.findtext("id"); base = i.removesuffix(".desktop"); keys = {plain(base.split(".")[-1]), plain(text(own(c, "name")))}
    keys |= {plain(l.text.removesuffix(".desktop").split(".")[-1]) for l in c.findall("launchable") if l.text}
    keys |= {plain(b.text) for b in c.findall("provides/binary")}
    keys |= {k + x for k in list(keys) for x in ("desktop", "editor", "qt", "app", "gtk")} | {"gnome" + k for k in keys}
    names = set().union(*(by[k] for k in keys if len(k) > 1 and k in by))
    if names or i.removesuffix(".desktop") in NAMES: cands[i] = (c, keys, sorted(names)[:40])

want = sorted({n for _, _, ns in cands.values() for n in ns})
with tempfile.TemporaryDirectory() as t:
    (Path(t) / "names.json").write_text(json.dumps(want))
    (Path(t) / "q.nix").write_text(f'''let pkgs = import {nixpkgs} {{ system = "x86_64-linux"; overlays = [ ]; config = {{ allowUnfree = true; allowAliases = false; }}; }};
  lib = pkgs.lib; safe = d: e: let r = builtins.tryEval (builtins.deepSeq e e); in if r.success then r.value else d;
  one = n: let m = safe {{ }} (let m = (lib.attrByPath (lib.splitString "." n) {{ }} pkgs).meta or {{ }}; in {{ h = lib.flatten [ (m.homepage or [ ]) ]; c = lib.flatten [ (m.changelog or [ ]) ];
    l = map (x: x.spdxId or x.shortName or x.fullName or "") (lib.filter lib.isAttrs (lib.flatten [ (m.license or [ ]) ])); }}); in {{ name = n; value = m; }};
in builtins.listToAttrs (map one (builtins.fromJSON (builtins.readFile ./names.json)))''')
    env = {**os.environ, "PATH": f"{Path.home()}/.nix-profile/bin:{os.environ['PATH']}"}
    meta = json.loads(subprocess.run(["nix-instantiate", "--eval", "--strict", "--json", f"{t}/q.nix"], check=True, capture_output=True, text=True, env=env).stdout)

def page(i, c, licenses):
    """What the store shows about an app."""
    short = i.removesuffix(".desktop")
    cnt, ids = rated.get(RATED.get(short, short).lower(), ([0] * 5, [])); total = sum(cnt)
    cats = {k.text for k in c.findall("categories/category")}
    icon = next((e.text for e in c.findall("icon") if e.get("type") == "remote" and e.get("width") == "128" and not e.get("scale")), "") or next((e.text for e in c.findall("icon") if e.get("type") == "remote"), "") or f"https://dl.flathub.org/repo/appstream/x86_64/icons/128x128/{i}.png"
    shots = []
    for s in sorted(c.findall("screenshots/screenshot"), key=lambda s: s.get("type") != "default")[:6]:
        im = [e for e in s.findall("image") if e.get(LANG) is None and e.text]
        small = min((e for e in im if e.get("type") == "thumbnail" and int(e.get("width", 0)) >= 600), key=lambda e: int(e.get("width")), default=None)
        big = min((e for e in im if int(e.get("width", 0)) >= 1200), key=lambda e: int(e.get("width")), default=next((e for e in im if e.get("type") == "source"), small))
        if small is None: small = big
        if small is not None: shots.append([small.text, (big if big is not None else small).text])
    when = max((int(e.get("timestamp") or 0) for e in c.findall("releases/release")), default=0)
    return {"i": i.removesuffix(".desktop"), "t": text(own(c, "name")), "s": text(own(c, "summary")), "b": body(c), "by": text(own(c, "developer/name")) or text(own(c, "developer_name")),
           "g": next((g for g, want_ in GROUPS if cats & want_), "tools"), "c": sorted(x for x in cats if x)[:12], "k": " ".join(k.text for k in (own(c, "keywords") if own(c, "keywords") is not None else []) if k.text and k.get(LANG) is None)[:300], "pic": icon, "shots": shots, "r": cnt if total else [], "ri": max(ids)[1] if ids else "",
           "u": next((u.text for u in c.findall("url") if u.get("type") == "homepage"), ""), "l": ", ".join(dict.fromkeys(filter(None, licenses))), "w": when}


rows, unsure, weak = {}, [], {}
for i, (c, keys, names) in cands.items():
    first = {plain(i.removesuffix(".desktop").split(".")[-1]), plain(text(own(c, "name")))}
    places = {place(u.text) for u in c.findall("url") if u.get("type") in ("homepage", "vcs-browser", "bugtracker", "help", "contribute")} - {None}
    words = set(re.findall(r"[a-z]{4,}", (text(own(c, "summary")) + " " + " ".join(body(c)[:2])).lower()))
    best = (0, 0, "")
    for n in names:
        p, m = pkgs[n], meta.get(n) or {}; last = plain(n.rpartition(".")[2])
        same = bool(places & {place(u) for u in m.get("h", []) + m.get("c", [])})
        exact = last in first; about = set(re.findall(r"[a-z]{4,}", p["d"].lower()))
        close = len(about & words) / max(1, len(about))
        score = 4 * same + 2 * exact + 2 * close + (plain(p["m"]) in keys)
        # Without the same homepage: the exact name, and half of our description's words.
        if (same and (last in keys or plain(p["m"]) in keys)) or (exact and close >= 0.5): best = max(best, (score, -len(n), n)); weak[n] = (i, same, round(close, 2), p["d"], text(own(c, "summary")))
    alike = [n for n in NAMES.get(i.removesuffix(".desktop"), []) if n in pkgs]
    if alike: best = (9, 0, alike[0])
    if not best[2]: unsure.append(i); continue
    n = best[2]; row = page(i, c, (meta.get(n) or {}).get("l", []))
    total = sum(row["r"])
    if n not in rows or (best[0], total) > rows[n][0]: rows[n] = ((best[0], total), row)


def flathub(i, c):
    """An app that only Flathub has."""
    lic = text(own(c, "project_license")); r = page(i, c, [lic] if lic and "LicenseRef" not in lic else [])
    v = max(((int(e.get("timestamp") or 0), e.get("version") or "") for e in c.findall("releases/release")), default=(0, ""))[1]
    return {**r, "v": v, "closed": not lic or "proprietary" in lic.lower() or lic.startswith("LicenseRef")}


def built(n):
    if pkgs[n]["l"]: return n, True   # closed source: put together on the PC
    h = Path(pkgs[n]["p"][0]).name[:32]
    for k in range(3):
        try:
            with urllib.request.urlopen(urllib.request.Request(f"https://cache.nixos.org/{h}.narinfo", method="HEAD", headers={"User-Agent": "store-data/1"}), timeout=20): return n, True
        except urllib.error.HTTPError as e:
            if e.code == 404: return n, False
        except OSError: pass
        time.sleep(1 + k)
    raise SystemExit(f"cache.nixos.org does not answer for {n}")


with cf.ThreadPoolExecutor(8) as ex: ok = dict(ex.map(built, rows))
with open(out / "store.jsonl.tmp", "w") as f:
    for n in sorted(rows):
        if ok[n]: f.write(json.dumps({"n": n, **rows[n][1]}, ensure_ascii=False, separators=(",", ":")) + "\n")
    ours = {rows[n][1]["i"] for n in rows if ok[n]}; only = 0
    for c in comps:
        i = c.findtext("id").removesuffix(".desktop")
        if c.get("type") == "desktop-application" and i not in ours and c.find("bundle") is not None:
            f.write(json.dumps({"n": "flathub:" + i, **flathub(c.findtext("id"), c)}, ensure_ascii=False, separators=(",", ":")) + "\n"); only += 1
(out / "store.jsonl.tmp").rename(out / "store.jsonl")
(keep / "weak.txt").write_text("\n".join(f"{n} | {w}" for n, w in weak.items() if n in rows and not w[1]))
(keep / "unsure.txt").write_text("\n".join(unsure))
print(f"{only} only from Flathub, {sum(ok.values())} of ours with a page, {len(ok) - sum(ok.values())} without a finished build, {len(unsure)} not sure (left out), {len(comps) - len(cands)} not in Nixpkgs by name")
