# ReviveOS

A Linux system that repairs itself. This is build 1: a terminal system, its installer, its
package manager and the Revive rescue system. A desktop comes in build 2.

**Status:** works in virtual machines, untested on real PCs. Do not install it on a PC you need.

## What it does

- The ISO starts straight into Revive, which installs ReviveOS over the internet or repairs an
  installed one. It can use a whole disk or only its free space.
- `pkg install firefox`, `pkg remove`, `pkg update`, `pkg undo`: about 90,000 packages, prebuilt by
  the Nixpkgs project. No Nix knowledge is needed.
- An update that does not start is undone by itself.
- If the PC does not start, Revive opens, finds the cause, fixes it and restarts to test it.

## Needs

A 64-bit PC with UEFI, Secure Boot turned off, 14 GB of disk space and an internet connection.

## Building

See "Build and test" in `CLAUDE.md`.

## License

GPL-3.0-or-later.
