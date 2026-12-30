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
- It comes with its own light games (chess, Solitaire, pinball, poker and more), music player with
  radio, calculator, Paint, file manager, terminal and app store.
- The handbook is built in: "Help" in the start menu, or `revive docs`. It works without internet.
- If the PC does not start, Revive opens, finds the cause, fixes it and restarts to test it.

## What your PC needs

**Minimum**
- 64-bit processor, about 2006 or newer. 32-bit PCs do not work.
- 1 GB of RAM for simple use, 2 GB for the web
- 16 GB of storage
- UEFI or an old BIOS, both work
- Internet for installing, or an offline ISO

**Recommended**
- 2 or more cores, about 2010 or newer
- 4 GB of RAM, 8 GB for bigger games
- 64 GB SSD

Secure Boot has to be off for now. Tested in virtual PCs down to 1 GB of RAM. Real PCs are not tested yet.

## Documentation

- [First steps](docs/start.md), [software](docs/packages.md), [the desktop](docs/desktop.md)
- [When the PC is stuck](docs/choke.md), [when something is broken](docs/repair.md)
- [Servers](docs/server.md)
- [Writing addons](docs/addons.md), [how it works inside](docs/inside.md)
- [Changing, building and testing ReviveOS](docs/develop.md)

## License

GPL-3.0-or-later.
