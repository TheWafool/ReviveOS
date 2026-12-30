# ReviveOS

A Linux system that keeps answering when an app goes wild, and repairs itself when it does not
start. Pictures and progress: **https://thewafool.github.io/ReviveOS/**

**Status:** works in virtual machines, untested on real PCs. Do not install it on a PC you need.
There is no download yet. The desktop is an early version.

![The desktop](docs/site/desktop.webp)

## What it does

- The ISO starts straight into Revive, which installs ReviveOS over the internet or repairs an
  installed one. It can use a whole disk or only its free space.
- `pkg install firefox`, `pkg remove`, `pkg update`, `pkg undo`: about 90,000 packages, prebuilt by
  the Nixpkgs project. No Nix knowledge is needed.
- An update that does not start is undone by itself.
- When memory runs out, greedy background apps are paused, not the desktop. The Pause key (or
  Super+Esc) pauses all apps, a second press closes the greedy ones.
- If the PC does not start, Revive opens, finds the cause, fixes it and restarts to test it.

## Needs

A 64-bit PC with UEFI, Secure Boot turned off, 14 GB of disk space and an internet connection.

## Building

See "Build and test" in `CLAUDE.md`.

## License

GPL-3.0-or-later.
