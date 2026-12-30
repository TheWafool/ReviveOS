# ReviveOS

Own Linux distro (not an Arch or NixOS fork). Goal: the PC never freezes, any app installs, and it can always repair itself. Name is provisional: a small "Revive OS" project already exists.

The rule for every choice (user, 2026-12-29): stable, reliable, fixable, fast, easy, secure. Easy Wi-Fi is essential.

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

## How it fits together
- `revive/`: one static program (musl), chosen by its name: `revive` (repair, install), `pkg`, `init` (stage 1), `modprobe`. `mkiso/`: developer tool for the catalog and ISO.
- `/nix/revive/versions/N` is a complete system; `current` links to one. `number` changes with every `pkg` action, `system` only with the base; each system has one boot file, `EFI/Linux/revive-SYSTEM.efi`.
- A new system gets 3 trial starts, then the boot menu goes back. `revive-boot-ok` decides whether a start was good.
- **Repair** (`auto.rs`): a failed start, or 3 unfinished ones, opens Revive by itself. Step 1 finds and fixes the cause, step 2 sets the user's system settings aside (`/etc/revive/set-aside`, never deleted), step 3 goes back a version. Each step restarts to test; state is in `/nix/revive/repair.json`.
- Vital `/etc` files are copied to `/nix/revive/good-etc` after every good start and put back if damaged.
- `/etc` belongs to the user: edited files are kept, a new default goes next to them as `.new`. Our units live in `/run/systemd/system`.
- **AI helper** (`revive ai`): last resort. Uses Kilo's free models without an account, which its docs allow; their makers may keep the data, so it asks first. OVHcloud's free service was dropped: 1000 characters per request and cut-off answers.

- **Look:** `screen.rs` (character grid, colors, console font), `window.rs` (the one window: lists, forms, buttons, package chooser), `logo.rs`, `splash.rs` (startup animation, its own process). `ui.rs` falls back to plain lines without a real terminal, or with `REVIVE_PLAIN=1`. The console can only use the first 8 colors as backgrounds.
- **Installer data:** `extras.txt` (package groups) and `keyboards.txt`. Fish becomes the login shell when it is ticked; if a login shell's package goes away, that user gets Bash.

## Build and test
- `tools/make-catalog.sh` (package list), then `tools/build.sh` (`FAST=1` for a quick, larger ISO). Output: `~/.cache/reviveos/out`. `tools/quick.sh VM` swaps only the program into a running VM.
- `tests/vm.sh` runs invisible VMs. `tests/golden.sh` makes a clean install, `tests/break.sh CASE` breaks a copy (fstab, accounts, systemd, target, hang, disk, network) and checks that it comes back. `tests/wizard.sh DIR VM` installs through the pages and photographs them. `tests/look.sh DIR` photographs the startup. `tests/try.sh` opens a window for the user. `tests/wifi-parts.sh` packs a simulated Wi-Fi router.
- The private catalog key is `~/.config/reviveos/catalog-key.pem`. Never commit it. Losing it means installed systems accept no more updates.

## Open
- Hosting for updates: none yet, so `server` in `/etc/revive/revive.conf` is empty.
- Secure Boot signing. It also blocks the in-place installer on most Windows PCs.
- Update pace (leaning to tested batches every week or two).
- Rules for using cache.nixos.org from another distro: ask them before any public release.
- BIOS-only PCs are not supported.

## Next
- **In-place installer** (after build 1): an app for Windows, later Linux, that shrinks the system, makes its own boot partition and restarts into Revive with the answers. "Replace" also installs next to the old system first, copies and checks the user's files, and removes the old system only later, when the user says so. Watch out for BitLocker, too little space, 100 MB EFI partitions and power loss.
- **Build 2:** desktop, own apps, anti-choke daemon and choke key. Plan and order: `docs/build-2.md`.
- **Build 3** (user's ideas, 2026-12-30): games, music and small apps as groups in the package chooser; `revive-devtools`, one package with everything needed to maintain and build ReviveOS plus its documentation; full (offline) editions for desktop and server. Server netinstall: a "Desktop or server?" question in the same ISO, unless the user wants a separate one. Offline packages must be read from the drive, not loaded into memory with the rescue system.
- **Build 4: repair kit.** A Ventoy-like USB stick: file storage, starting and writing ISOs, repairing other Linux and Windows PCs and Intel Macs, and an AI helper that runs the official tools with the user's own subscriptions (login encrypted on the stick). Microsoft's repair tools cannot be shipped.
- **Documentation:** in depth, in `docs/`, shipped with every version and readable offline by people and AI models. Start it in build 2.
- **Hosting (proposed, not decided):** GitHub Releases in a public repo for our own packages and the signed catalogs. Everything else comes from cache.nixos.org.

## Status
- Build 1 (terminal system) works in VMs, 2026-12-29. Real hardware is untested.
- Build 2, step 1 (new Revive look, installer, fish): works in VMs, 2026-12-30. Next: step 2, graphics and sound.
- Anti-choke experiment: passed (`experiments/anti-choke/`).
- Steam and Roblox Studio (Vinegar) reach their login screens from Nixpkgs (`experiments/nix-apps/`). GPUs need `/run/opengl-driver` to link to Nix's Mesa.
