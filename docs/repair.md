# When something is broken

## The short way

| Trouble | What to do |
|---|---|
| An app hangs or the PC is slow | Pause key, or Super+Esc (`revive docs choke`) |
| Something is wrong since an update or install | `pkg undo` |
| The system behaves strangely | `revive repair` |
| The PC does not start | Wait: after a failed start Revive opens and repairs by itself |
| Nothing starts from the drive | Start from the ISO or the repair kit, choose "Repair" |

## What Revive does

Revive is a small second system on the drive. It does not depend on the normal one. It starts by itself when a
start of ReviveOS failed, or three starts in a row never finished. You can also choose it in the boot menu, or run
`revive rescue` to restart into it.

It goes from the mildest cure to the strongest and **restarts after each step to test it**:

1. **Find the cause and fix only that:** damaged account files, wrong lines in `/etc/fstab`, a full drive, damaged
   packages, a service whose settings are broken, missing boot files.
2. **Set your system settings aside.** Changed files from `/etc` that affect the start move to
   `/etc/revive/set-aside`. They are never deleted; you can copy them back one by one.
3. **Go back a version**, as `pkg undo` does.

Your files in `/home` are not touched by any step.

## By hand

```
revive             menu
revive repair      find out what is wrong and fix it
revive fix-boot    rebuild everything needed to start
revive undo        go back to an earlier version
revive check       find and fix damaged packages and settings
revive wifi        connect to Wi-Fi
revive rescue      restart into the rescue system
```

`revive check` compares every package with its checksum and downloads damaged ones again.

## Boot menu

It shows for a moment at power-on; press a key to stop it (on UEFI PCs the space bar). It lists the current system,
earlier ones, and Revive. Every entry is one file that holds everything it needs, so one broken entry never
affects the others.

## The repair kit

A USB stick with Revive, more repair tools, and other systems' installers. It also repairs other Linux
systems and Windows (boot files, damaged file systems, forgotten Windows passwords). Copy files off a failing drive
before anything else.

## Asking for help

`journalctl -b -p warning` shows warnings since the start, `journalctl -b -1` the whole start before. These, with
the output of `revive check`, answer most questions.
