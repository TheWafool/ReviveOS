# ReviveOS

Own Linux distro (not an Arch or NixOS fork). Goal: the PC never freezes, any app installs, and it can always repair itself. The name stays ReviveOS (user, 2026-12-30), although a small "Revive OS" project exists. Check trademarks before the first public download.

The rule for every choice (user, 2026-12-29): stable, reliable, fixable, fast, easy, secure. Easy Wi-Fi is essential.

## Decisions
- **Packages:** Nixpkgs is the source for the system and most apps; Flathub is the second source, for apps only (user, 2026-12-30). An app in both comes from Nixpkgs. `pkg undo` does not cover Flathub apps, they belong to the user account. Our own Rust package manager reads a ready-made catalog and downloads finished builds. Users never see the Nix language, flakes or `configuration.nix`; `/nix/store` stays because its paths are baked into the binaries. Commands: `install`, `remove`, `update`, `undo`.
- **Kernel:** stock plus config, then BPF, and patches only when those cannot do it.
- **Anti-choke:** a small daemon below the desktop. Reserve RAM for the desktop first, then squeeze idle apps, then pause the worst background hog. The app in use is the last resort.
- **Choke key:** first press pauses all apps and lists hogs, second press kills only the hogs, holding it kills every app.
- **Drawing:** our QML windows use Qt's software renderer (`//@ pragma Env`, not inherited by apps started from them): less than half the memory, and bad graphics drivers cannot break them. So no shader effects (`MultiEffect`, `RectangularShadow`, `ClippingRectangle`); `Glass.qml` shows how.
- **Boot:** systemd-boot (GRUB only on PCs without UEFI), one self-contained file per system version, no shared config, never overwrite, automatic fallback, and a "Revive" rescue system on the drive. The ISO is that rescue system plus the installer.
- **Hardware:** 64-bit PC first, then generic ARM64, then device profiles for phones and boards.
- **Desktop:** our own, between MATE and KDE and very customizable; any other desktop can be installed. Start on labwc; measure Quickshell's RAM use before choosing it.
- **Look:** `design-system/MASTER.md`: dark teal; flat on the text screen, glass on the desktop. Our own artwork. Default layout: one bottom taskbar.
- **Kernel versions:** current stable (7.3.x on 2026-12-29) for the system, current long-term (6.18.x) for rescue. Move to a new series only after a few point releases.
- **Own apps** (Rust and QML, one shared look and settings system): Files, Terminal, Control Center, Monitor (choke controls), Store, Revive (repair), and later Agent, a light coding harness. Never swap a planned app of our own for a ready-made one without asking. foot stays as the fallback terminal (Super+Shift+Enter).
- **Music and radio** (`music.rs`, `music.qml`, package `revive-music`): a service of about 5 MB plays, `pw-cat` makes the sound; window and taskbar talk to it over a socket. It has memory of its own in `session.slice`, so the guard never pauses it. Stations come from radio-browser.info (public domain; it asks for a program name, a random server and a click report). `mus-cli` is an optional downloads add-on.
- **Games** (offline, no ads or accounts, about 50 MB RAM each), all written new: chess, Solitaire, FreeCell, Spider, Hearts, Minesweeper, pinball (own table "Pulse"), blackjack and poker (play chips only, user 2026-12-30). They are part of our program; the package `revive-games` only makes them appear. Never ship Space Cadet's art or sound.
- **Small apps** (package `revive-accessories`): calculator (`rules/calc.js`), Paint (`paint.qml`, fill in `fill.rs`), sound recorder (`record.rs`). Sticky notes are a desktop widget.
- Our own optional apps are in the program; their packages only make them appear (`desktop::CHOICES`). `version.rs` writes `mimeinfo.cache`, so installed apps open the files they know.
- Games and media are an installer checkbox, so the ISO stays small.
- Other apps: extension first, small patch second. Never fork a browser.
- **Rollout:** a VM until it runs Steam, Vinegar and Claude Code, then a separate drive. Keep CachyOS until then.

## How it fits together
- `revive/`: one static program (musl), chosen by its name: `revive` (repair, install), `pkg`, `init` (stage 1), `modprobe`. `mkiso/`: developer tool for the catalog and ISO.
- `/nix/revive/versions/N` is a complete system; `current` links to one. `number` changes with every `pkg` action, `system` only with the base; each system has one boot file, `EFI/Linux/revive-SYSTEM.efi`.
- A new system gets 3 trial starts, then the boot menu goes back. `revive-boot-ok` decides whether a start was good.
- **PCs without UEFI** (`bios.rs`, `bios.cfg`): GRUB starts the kernel from inside the same `revive-SYSTEM.efi`. Next to it, `.boot` says where kernel and initrd are, `.try` counts trial starts. GRUB's script is inside its own image, so there is no shared config. Another system on the drive stays in the menu (its start sector is in `before.bin`).
- **Games:** `revive/desktop/NAME.qml` on the shared window `Game.qml`; rules are plain JavaScript in `desktop/rules/`, chess is `chess.rs` (`revive chess-host`, one JSON line for each question). QML does not notice changes inside an object: replace the object after a move.
- **Repair** (`auto.rs`): a failed start, or 3 unfinished ones, opens Revive by itself. Step 1 finds and fixes the cause, step 2 sets the user's system settings aside (`/etc/revive/set-aside`, never deleted), step 3 goes back a version. Each step restarts to test; state is in `/nix/revive/repair.json`.
- If the PC runs but a needed service is down (`NEEDED`), its changed settings are set aside at once, without a restart; the desktop says so (`revive desk repaired`).
- Vital `/etc` files are copied to `/nix/revive/good-etc` after every good start and put back if damaged.
- `/etc` belongs to the user: edited files are kept, a new default goes next to them as `.new`. Our units live in `/run/systemd/system`.
- **No AI help in Revive** (removed at the user's wish, 2026-12-30: practically useless). Repair has to manage on its own.
- **Services** (`services.rs`): Nixpkgs packages bring none that work here, so server tools get theirs from this table. The installer turns on what was ticked. There is no firewall yet.
- **Text screen:** `screen.rs` (character grid, colors, console font), `window.rs` (the one window: lists, forms, buttons, package chooser), `logo.rs`, `splash.rs` (startup animation, its own process). `ui.rs` falls back to plain lines without a real terminal, or with `REVIVE_PLAIN=1`. The console can only use the first 8 colors as backgrounds.
- **Installer data:** `extras.txt` (package groups, `| home` or `| server` limits a group to an edition; **only free software**, no Steam or Claude Code, user 2026-12-30; `tests/extras.py` checks it and the build stops on a violation) and `keyboards.txt`. Fish becomes the login shell when it is ticked; if a login shell's package goes away, that user gets Bash.

## Repair kit
- Ventoy's engine under our menu (`tools/kit/`), plus `/revive-kit/` on the stick: `tools.sqfs` (programs), `ai/` (official Claude Code), `private.vault` (encrypted login), `revive`. Code: `kit.rs`, `other.rs` (repairs other Linux and Windows systems), `vault.rs`.
- The rescue system mounts the stick read-only at `/run/stick` and links the tools in. It has no udev and leaves out gconv, so tools that need either must be tested there.
- The AI helper runs in memory; a guard process wipes its folder however it ends. The Claude Code binary may be on a private stick but not be offered for download.
- `tools/kit.sh` builds the stick's folder, `tools/kit-to-stick.sh /dev/sdX` copies it to a stick that has Ventoy and compares it. It deletes nothing.
- **Offline ISOs** (`OFFLINE="home server" tools/build.sh`; Home 2.5 GB, Server 1.6 GB): `tools/offline.py` puts cache.nixos.org's own files and signatures into `/packages` of the ISO, `packed.rs` finds the drive (or the ISO file on a Ventoy stick, by "offline" in its name) and `store.rs` reads from it first.
- One ISO for both editions: the installer's first page asks Home or Server.

## Build and test
- `tests/server.sh` installs every server package and checks each service. `tests/apps.sh install|open DIR` does the same for the desktop apps, with photos.
- Kit: `tests/kit.sh source|make|start` (virtual sticks), `tests/repair-others.sh arch|debian|windows` (breaks and repairs real systems), `tests/kit-ai.py` (looks for traces), `tests/tool.sh` (only the program). `CACHE=unsafe` makes throwaway VMs much faster. `tests/watch.py VM...` shows running VMs live for the user.
- `tests/update.sh VM` updates a running test PC to the current code. `tests/mirror.py` keeps downloads for tests (`mirror =` in revive.conf). `tests/mouse.py` uses the mouse (exact coordinates, 1280x800). `tools/art/wallpaper.py` draws the wallpaper; icons for built-in apps are in `revive/desktop/data/icons`.
- `tools/store-data.py DIR` makes `store.jsonl` (descriptions, pictures, ratings from Flathub and ODRS), which the catalog build needs.
- `node tests/games/calc.mjs` checks the calculator. `SOUND=FILE.wav tests/vm.sh start NAME disk` gives a test PC a sound card and records what it plays.
- QML's JavaScript lacks `trimStart`, `??=` and `||=`; its canvas ignores `putImageData` (use `drawImage`) and remembers pictures by name.
- Games: `node tests/games/rules.mjs` plays thousands of games; `cargo test --release levels_differ -- --ignored` lets the chess levels play each other. Art: `tools/art/cards.py`, `chess.py`, `pinball.mjs`, `game-icons.py`.
- `BIOS=1 DISK=ide-hd tests/vm.sh start NAME iso` is a PC without UEFI; `MEM=1024` a small one, `ALONE=1` one without internet.
- `tests/desk.sh VM` logs in to the desktop of a running test PC.
- `tools/make-catalog.sh` (package list), then `tools/build.sh` (`FAST=1` for a quick, larger ISO). Output: `~/.cache/reviveos/out`. `tools/quick.sh VM` swaps only the program into a running VM.
- `tests/vm.sh` runs invisible VMs. `tests/golden.sh` makes a clean install, `tests/break.sh CASE` breaks a copy (fstab, accounts, systemd, target, hang, disk, network) and checks that it comes back. `tests/wizard.sh DIR VM` installs through the pages and photographs them. `tests/look.sh DIR` photographs the startup. `tests/try.sh` opens a window for the user. `tests/wifi-parts.sh` packs a simulated Wi-Fi router.
- The private catalog key is `~/.config/reviveos/catalog-key.pem`. Never commit it. Losing it means installed systems accept no more updates.

- Building on ReviveOS: `pkg install revive-devtools` (list in `tools/base.nix`), `tools/setup.sh`, `tools/build.sh`. Nix gets a store of its own there (`tools/own.sh`), because `pkg` deletes what it does not know. The Nixpkgs version is pinned in `tools/nixpkgs.url`.
- Handbook: `docs/*.md` (`docs.rs`, `help.qml`, `revive docs`); a new chapter goes into both. Keep it right when behavior changes.

## Open
- Hosting for updates: none yet, so `server` in `/etc/revive/revive.conf` is empty.
- Secure Boot signing. It also blocks the in-place installer on most Windows PCs.
- Update pace (leaning to tested batches every week or two).
- Rules for using cache.nixos.org, Flathub and ODRS from another distro: ask them before any public release.

## Next
- **In-place installer** (after build 1): an app for Windows, later Linux, that shrinks the system, makes its own boot partition and restarts into Revive with the answers. "Replace" also installs next to the old system first, copies and checks the user's files, and removes the old system only later, when the user says so. Watch out for BitLocker, too little space, 100 MB EFI partitions and power loss.
- **Repair kit** (built before build 3 at the user's wish): see "Repair kit" below. Microsoft's repair tools cannot be shipped. Still to do: a launcher for Claude on a running Windows PC (needs a Windows Rust target), Codex.
- **Hosting (proposed, not decided):** GitHub Releases in a public repo for our own packages and the signed catalogs. Everything else comes from cache.nixos.org.

## Desktop: what the user decided (2026-12-30)
- Bottom bar like KDE's; the desktop switcher is not on it by default. Everything on it is a movable widget with its own settings, changed in a real editor (`Editor.qml`), not a list of switches.
- **Addons:** folders with an info file and `main.lua`; Lua, not a language of our own. An addon can bring widgets, panels, shortcuts, search results, background jobs and settings. Each runs as its own limited process, so it can never freeze the desktop. One documentation page for people and agents, `revive addon new NAME`. Built; documentation: `docs/addons.md`.
- **Look: KDE's order and customizing, Windows 7's glass and depth**, with our own art (user: "I love kde and windows 7"). Rejected before: flat teal on teal ("too flat", "tech demo"), and frosted panels on 3D waves with a centered clock ("very ai-designed").
- **Website:** `docs/index.html`, served by GitHub Pages from `main` at https://thewafool.github.io/ReviveOS/. No downloads until the desktop is tested on real PCs and cache.nixos.org has been asked. Donations: Cash App `$youbeenwaffled`. Never put the user's real name or bank details in the repo or on the site.
- Repo: github.com/TheWafool/ReviveOS, public. Commit only with the GitHub noreply address, which is set in this repo.

## Status
- Build 1 (terminal system) works in VMs, 2026-12-29. Real hardware is untested. PCs without UEFI: install, start, going back and repair work in VMs (2026-12-30, down to 1 GB of RAM); starting from a USB stick works there too, in a VM.
- Build 2, step 1 (new Revive look, installer, fish): works in VMs, 2026-12-30. Steps 2 to 4 (graphics, sound, login screen, guard with choke key, first desktop) run in a VM: `pkg install revive-desktop`. Tested there by mouse: start menu, right-click menus, calendar, quick settings, minimizing, and the taskbar editor (drag in, drag off, undo, ready-made bars). Idle memory with the desktop: about 500 MB in total (2026-12-30, VM). Files, Terminal and a store with pictures, ratings and Flathub are built.
- Build 3: games, music and radio, and the small apps are done and were used in a VM, 2026-12-30. `revive-devtools` built the ISO inside a clean ReviveOS, and that ISO installs. Both offline ISOs install without a network (UEFI and BIOS). Tested by mouse: updates and Wi-Fi in Control Center.
- Repair kit, 2026-12-29: in VMs it starts through Ventoy, installs Home and Server, and repairs a broken Arch, Debian and Windows 10 (boot files). Not tested: a real PC, logging in to Claude, Windows password and registry repair, copying a failing drive, finding deleted files.
- With the final ISO of 2026-12-30, all seven cases of `tests/break.sh` came back by themselves (12 to 116 s), and the kit stick started with UEFI and BIOS and installed Home without internet, all in VMs.
- Anti-choke experiment: passed (`experiments/anti-choke/`).
- Steam and Roblox Studio (Vinegar) reach their login screens from Nixpkgs (`experiments/nix-apps/`). GPUs need `/run/opengl-driver` to link to Nix's Mesa.
