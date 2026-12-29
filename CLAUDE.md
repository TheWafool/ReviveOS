# ReviveOS

Own Linux distro (not an Arch or NixOS fork). Goal: the PC never freezes, any app installs, and it can always repair itself. Name is provisional: a small "Revive OS" project already exists.

## Decisions
- **Packages:** Nixpkgs is the only source. Our own Rust package manager reads a ready-made catalog and downloads finished builds. Users never see the Nix language, flakes or `configuration.nix`; `/nix/store` stays because its paths are baked into the binaries. Commands: `install`, `remove`, `update`, `undo`.
- **Kernel:** stock plus config, then BPF, and patches only when those cannot do it.
- **Anti-choke:** a small daemon below the desktop. Reserve RAM for the desktop first, then squeeze idle apps, then pause the worst background hog. The app in use is the last resort.
- **Choke key:** first press pauses all apps and lists hogs, second press kills only the hogs, holding it kills every app.
- **Boot:** systemd-boot, one self-contained file per system version, no shared config, never overwrite, automatic fallback, and a "Revive" rescue system on the drive. The ISO is that rescue system plus the installer.
- **Hardware:** 64-bit PC first, then generic ARM64, then device profiles for phones and boards.
- **Desktop:** our own, between MATE and KDE and very customizable; any other desktop can be installed. Start on labwc; measure Quickshell's RAM use before choosing it.
- **Look:** similar to KDE (Breeze-like, modern), our own artwork. Default layout: one bottom taskbar.
- **Kernel versions:** current stable (7.3.x on 2026-12-29) for the system, current long-term (6.18.x) for rescue. Move to a new series only after a few point releases.
- **Own apps** (Rust, one shared look and settings system): Control Center, Monitor (choke controls), Store, Revive (repair), and later Agent, a light coding harness.
- **Music and radio:** one offline-first app with a taskbar mini player and reserved RAM. `mus-cli` is an optional downloads add-on.
- **Games** (offline, no ads or accounts, target under 50 MB RAM for simple ones): chess (from `~/Projects/chess`), Minesweeper, Solitaire, FreeCell, Spider, Hearts, and our own pinball table. Never ship Space Cadet's art or sound.
- **Small apps:** paint, sticky notes, sound recorder, calculator, desktop gadgets.
- Games and media are an installer checkbox, so the ISO stays small.
- Other apps: extension first, small patch second. Never fork a browser.
- **Rollout:** a VM until it runs Steam, Vinegar and Claude Code, then a separate drive. Keep CachyOS until then.

## Open
- Update pace (leaning to tested batches every week or two), Secure Boot signing, how `/etc` and services are managed.
- Rules for using cache.nixos.org from another distro: ask them before any public release.

## Status
- Anti-choke experiment: passed (`experiments/anti-choke/`).
- Nixpkgs outside NixOS (`experiments/nix-apps/`): both GPUs work once `/run/opengl-driver` links to Nix's Mesa, and Claude Code starts. Steam needs `/etc/zoneinfo` to exist.
- Steam and Roblox Studio (Vinegar) both reach their login screens from Nixpkgs. Nixpkgs is locked in.
- Next: milestone plan, then boot a terminal system in a VM.
