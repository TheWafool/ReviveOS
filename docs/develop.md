# Changing, building and testing ReviveOS

This chapter is for people and for AI agents. `CLAUDE.md` in the source has the decisions behind the system and
the current state; read it before larger changes.

## Set up

On ReviveOS:

```
pkg install revive-devtools
git clone https://github.com/TheWafool/ReviveOS
cd ReviveOS
tools/setup.sh
```

`revive-devtools` has every program the build and the tests use. `tools/setup.sh` downloads what is not a program:
the Rust toolchain, the pinned Nixpkgs and its package list, and it makes a signing key of your own if you
have none. It changes nothing outside `~/.cache/reviveos`, `~/.config/reviveos` and `~/.rustup`.

The scripts that draw our pictures (`tools/art`) also need Pillow, NumPy and fontTools: make a Python environment with
`python3 -m venv`.

On another Linux you need the programs listed as `devtools` in `tools/base.nix`, and Nix.

What it takes: about 25 GB of free space, and 8 GB of RAM to make the package list. Everything else works with 4 GB.

## Change something and see it

| You changed | See it with |
|---|---|
| Rust in `revive/src` | `cargo test -q -p revive`, then `cargo run -p revive -- COMMAND` |
| An app or the taskbar in `revive/desktop` | `quickshell -p revive/desktop/NAME.qml` |
| The handbook in `docs/` | `cargo run -p revive -- docs NAME` |
| Anything, in a test PC | `tools/quick.sh NAME` puts your program into a running one |

## Build

```
tools/build.sh            the program, the signed catalog and the ISO
FAST=1 tools/build.sh     compresses less: sooner ready, larger
OFFLINE="home server" tools/build.sh     also the ISOs that need no internet
```

The result is in `~/.cache/reviveos/out`. The steps are:

1. `tools/base.nix` names the packages of the system, the desktop and the rescue system. Nix turns the names into
   store paths and downloads them. This is the only place where Nix is used.
2. `cargo` builds `revive`, one static program.
3. `mkiso catalog` writes the list of all packages and signs it with `~/.config/reviveos/catalog-key.pem`.
4. `mkiso iso` makes the rescue system and the ISO.

An ISO trusts the catalogs signed with the key in `revive/catalog-key.pub`. `tools/setup.sh` puts your key there, so
**your systems get updates from you, not from us.** Never publish the private key. If it is lost, installed systems
accept no more updates.

## Test

Test PCs are invisible virtual machines. They live in `~/.cache/reviveos/vm`.

```
tests/vm.sh start NAME iso               start the ISO with an empty drive
tests/vm.sh start NAME disk              start what was installed
tests/vm.sh run NAME 30 'COMMAND'        run something as root, wait 30 seconds at most
tests/vm.sh shot NAME picture.png        photograph the screen
tests/vm.sh stop NAME
tests/try.sh                             the same in a window you can use
```

| Test | What it proves |
|---|---|
| `cargo test -q` | Single parts |
| `tests/golden.sh` | A clean install starts |
| `tests/break.sh CASE` | A broken system comes back by itself: `fstab`, `accounts`, `systemd`, `target`, `hang`, `disk`, `network` |
| `tests/server.sh` | Every server package runs its service |
| `tests/apps.sh install`, `tests/apps.sh open DIR` | Every offered app installs and opens |
| `node tests/games/rules.mjs` | Thousands of games end correctly |

`BIOS=1` starts a test PC without UEFI, `ALONE=1` one without internet, `MEM=1024` one with 1 GB of RAM, `SOUND=file.wav` records what it plays.

## Common changes

- **Offer another app in the installer:** a line in `revive/src/extras.txt`. Only free software;
  `python3 tests/extras.py` checks it, and the build stops if it is not.
- **Put another package on the offline ISOs:** `MORE` in `tools/offline.py`.
- **Add a package to every system:** `base` in `tools/base.nix`. To the desktop: `desktop`.
- **Give a server package a service:** an entry in `revive/src/services.rs`.
- **A new default in `/etc`:** `revive/src/etc.rs`. A file the user changed is never overwritten.
- **A new repair:** `find_and_fix` in `revive/src/auto.rs`, and a case in `tests/break.sh` that fails without it.
- **A new app of our own:** `revive/desktop/NAME.qml` with the frame `App.qml`, and a menu entry in
  `data/applications`. Colors and sizes come from `Theme.qml`; the rules are in `design-system/MASTER.md`.
- **A new widget for one person:** write an addon instead (`revive docs addons`).

## Release

1. `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
2. `tools/build.sh`, then `tests/golden.sh` and all cases of `tests/break.sh` with that ISO.
3. Put the folder `out/server` on a web server. Installed systems look there (`server =` in
   `/etc/revive/revive.conf`) when someone runs `pkg update`.
4. Update an older installation and go back once with `pkg undo`.

## Rules

- **Never overwrite, always make new.** Whatever is written while the system runs must survive a power cut at any moment.
- **Nothing of the user's is deleted.** What gets in the way is moved and mentioned.
- **The desktop must stay light:** no shader effects, no window that keeps working in the background.
- **Say it plainly.** Messages say what happened and what to do next, without technical words.
