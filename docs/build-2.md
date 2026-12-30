# ReviveOS build 2: the desktop

Goal: a PC you can use every day that never freezes. Built and tested in a VM first.

## What you decided
- Dark teal, flat, rounded. KDE-like, one bottom taskbar.
- Our own: taskbar, start menu, notifications, Control Center, Store, choke controls, file manager, terminal.
- Must work: window snapping, taskbar previews, desktop icons and widgets, several desktops.
- Games, music and the small apps wait for build 3.
- Package chooser in the installer, like CachyOS: tick a whole group, or open it and tick single packages.

## Steps, in order
1. **New Revive look (approved, being built now):** one centered window, logo, startup animation, clearer install page, package chooser, automatic restart after installing that you can cancel, fish.
2. **Graphics and sound:** Intel, AMD and Nvidia drivers, sound, Bluetooth, login screen.
3. **Never freezes:** the anti-choke service and the choke key. It comes before the desktop, so everything after it is built on it.
4. **First desktop you can try:** window manager, taskbar, start menu, wallpaper, snapping, several desktops.
5. **Rest of the desktop:** previews, icons and widgets, notifications, Control Center with easy Wi-Fi.
6. **Our apps:** terminal, file manager, Store, choke controls, Revive in a normal window.
7. **Daily apps:** Steam with a real game, Roblox Studio, Claude Code, a browser. Then "Desktop" becomes a choice in the installer.

You get something to try in a VM after steps 1, 4, 5, 6 and 7.

## What it is built with
- **Windows:** labwc, an existing window manager. It already has snapping, several desktops and most of what previews need. Previews may miss pop-up windows of older apps.
- **Taskbar, menu, widgets:** Quickshell, because looks are quick to change there. If the whole desktop needs more than 700 MB when idle, I write them in Rust instead.
- **Our apps and the choke service:** Rust, because it is light and Revive already uses it. The terminal builds on Alacritty's engine.

## How we know it works
- A memory hog and a heavy build run while the mouse and taskbar stay smooth, measured.
- If the desktop does not start, Revive repairs it by itself.
- Idle memory is measured at every step.

## Limits
- Your PC has Intel and AMD graphics, so I cannot test Nvidia here.
- Real Wi-Fi and graphics need a test from a USB drive on a real PC, best after step 4.
- After build 2: in-place installer for Windows, hosting for updates, Secure Boot, the larger AI agent.
