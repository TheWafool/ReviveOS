# First steps

ReviveOS is a Linux system that keeps answering when an app goes wild, and repairs itself when it does not
start. This handbook is part of every installed system and works without internet:

- `revive docs` lists the chapters, `revive docs packages` shows one.
- On the desktop: start menu, "Help".
- As files: `/run/current-system/docs/`. AI agents should read them there.

## What the PC needs

- 64-bit processor, about 2006 or newer. 32-bit PCs do not work.
- 1 GB of RAM for simple use, 2 GB for the web, 4 GB to be comfortable.
- 16 GB of storage, better a 64 GB SSD.
- UEFI or an old BIOS. Secure Boot has to be off.
- Internet for installing, unless you use an offline ISO.

## Which ISO

| ISO | Size | For |
|---|---|---|
| `reviveos-VERSION-x86_64.iso` | 160 MB | Downloads what you choose while installing |
| `...-home-offline-...` | 2.5 GB | Home without internet, with Firefox, LibreOffice, VLC and more |
| `...-server-offline-...` | 1.6 GB | Server without internet, with every server package except Jellyfin |

All three also repair. Without internet, the installer only offers what is on the drive.

## Installing

1. Write the ISO to a USB stick, or copy it to a stick with Ventoy.
2. Start the PC from the stick (often F12 or F8 at power-on). The ISO starts straight into Revive.
3. Choose "Install ReviveOS", then Home (with a desktop) or Server (text only).
4. Connect to Wi-Fi if there is no cable and the ISO needs internet. Revive lists the networks.
5. Choose a whole drive, or only the free space of one. **A whole drive is erased.** Other systems on the drive
   stay if you choose free space.
6. Tick the apps you want. A group can be ticked as a whole or opened. Everything offered is free software.
7. Name, password, time zone, keyboard. Then the installation downloads and restarts.

The drive gets three areas: a small boot partition, and one btrfs partition with separate places for the
system (`@`), the packages (`@nix`) and your files (`@home`).

## The first minutes

- **Start menu:** the round button, or the Super (Windows) key. Type to search.
- **Apps:** "Get apps" in the start menu, or `pkg install NAME` in a terminal.
- **Settings:** "Control Center" in the start menu: network, Bluetooth, sound, screens, look, power, addons,
  updates.
- **Something hangs:** press the Pause key, or Super+Esc. See `revive docs choke`.
- **Something broke:** `pkg undo` takes back the last change of packages. See `revive docs repair`.
