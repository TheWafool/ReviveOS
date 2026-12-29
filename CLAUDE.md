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
- **Rollout:** a VM until it runs Steam, Vinegar and Claude Code, then a separate drive. Keep CachyOS until then.

## Open
- Default panel layout, update pace, Secure Boot signing, how `/etc` and services are managed.
- Rules for using cache.nixos.org from another distro: ask them before any public release.

## Status
- Anti-choke experiment: passed (`experiments/anti-choke/`).
- Next: check that Steam, Vinegar and graphics run from Nixpkgs outside NixOS.
