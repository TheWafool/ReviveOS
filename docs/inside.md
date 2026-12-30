# How it works inside

For people and AI agents who want to change or repair the system itself.

## Parts

| Part | What it is |
|---|---|
| Linux | The current stable kernel; the rescue system has a long-term one |
| systemd | Starts and watches services |
| `revive` | One static Rust program that does everything of our own. Its name decides its role: `revive`, `pkg`, `init` (first program in the initrd), `modprobe` |
| Nixpkgs | Where packages come from. The Nix program itself is not used on an installed system |
| labwc, Quickshell | Window manager, and what our taskbar and apps are drawn with (QML) |

## Disk

One btrfs partition with three subvolumes, and one FAT partition for starting:

| Place | Subvolume | What |
|---|---|---|
| `/` | `@` | `/etc`, `/var`, `/root` |
| `/nix` | `@nix` | Packages and versions |
| `/home` | `@home` | Your files |
| `/boot` | FAT | Boot files. Only mounted while it is used, so a crash cannot damage it |

## Versions

`/nix/revive/versions/N` is one complete system:

- `version.json`: the packages it is made of, when and why it was made.
- `sw/`: links to everything in its packages (`bin`, `share`, `lib`, `etc`).
- `systemd/`, `desktop/`, `docs/`, `glibc/`, `bin/revive`: units, our desktop, this handbook, the C library, our
  program.

`/nix/revive/current` links to the version in use, `/run/current-system` to the one that is running. Each version
has two numbers: `number` changes with every `pkg` action, `system` only when the kernel, base packages or our
program change. Every `system` has its own boot file.

`pkg` never edits a version. It builds a new folder under a temporary name, writes it to the drive and renames
it. A power cut leaves either the old state or the new one.

## Starting

1. **Firmware** starts systemd-boot (UEFI) or GRUB (BIOS).
2. **One boot file**, `/boot/EFI/Linux/revive-SYSTEM.efi`, holds the kernel, drivers, settings and `init`. Nothing is
   shared between boot files. On BIOS PCs a small `.boot` file next to it says where the kernel is inside it.
3. **`init`** (our program) loads drivers, finds the partition, checks it and mounts the subvolumes.
4. **`activate`** links the version's files into place and merges defaults into `/etc`.
5. **systemd** starts the rest. `revive-boot-ok` decides whether the start was good.

A new system has three trial starts, counted by the boot menu. If none was good, the menu takes the one before.

## /etc belongs to you

Defaults come with the version. A file you changed is kept, and a newer default is written next to it as `NAME.new`.
Our own units are not in `/etc` but in `/run/systemd/system`, made new at each start.

`/etc/revive/revive.conf` has the settings of `pkg`:

```
server = https://...    where updates come from; empty means no updates
mirror = https://...    a closer copy of cache.nixos.org; empty means none
```

## Catalog

The list of all packages is made ahead of time (`mkiso catalog`), so no PC has to work it out itself.
`index.json` names the newest list and carries an Ed25519 signature; the public key is inside `revive`. Every
package is checked against its checksum and the signature of cache.nixos.org before it is used.

## Never freezing

`revive guard` runs with real-time priority and memory that cannot be swapped out. It reads the kernel's pressure
numbers (`/proc/pressure/memory`) and acts on control groups: `memory.reclaim` to squeeze, `cgroup.freeze` to pause,
`cgroup.kill` to end. `session.slice` (desktop, sound, music) has reserved memory; `app.slice` has the apps.

## Repair

State is in `/nix/revive/repair.json`. After every good start, copies of the files nobody can log in without
(`passwd`, `shadow` and others) go to `/nix/revive/good-etc`. `init` puts them back if they are damaged.

## Source files

All in `revive/src/`:

| File | What it does |
|---|---|
| `main.rs` | All commands |
| `pkg.rs`, `store.rs`, `nar.rs`, `catalog.rs`, `flat.rs` | Packages: commands, download and storage, archive format, package list, Flathub |
| `version.rs`, `etc.rs`, `activate.rs`, `services.rs` | Making a version, `/etc`, putting it into place, services |
| `boot.rs`, `bios.rs`, `init.rs`, `modules.rs`, `splash.rs` | Boot files, starting, drivers, startup picture |
| `auto.rs`, `repair.rs`, `disks.rs`, `other.rs` | Repair, also of other systems |
| `setup.rs`, `extras.txt`, `keyboards.txt` | Installer and what it offers |
| `guard.rs` | Never freezing, choke key |
| `desktop.rs`, `preview.rs`, `files.rs`, `term.rs`, `addon.rs` | What the desktop and its apps ask our program to do |
| `music.rs`, `record.rs`, `fill.rs`, `chess.rs` | Engines of single apps |
| `screen.rs`, `window.rs`, `ui.rs`, `logo.rs` | Text screen |
| `kit.rs`, `vault.rs` | Repair kit |

The desktop is in `revive/desktop/`, built into the program and written out with each version.
