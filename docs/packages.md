# Installing and updating software

## Two sources

- **Nixpkgs**, through `pkg`: the system itself and about 90,000 packages, downloaded ready-made.
- **Flathub**, for apps Nixpkgs does not have. They belong to your user account only.

The store window ("Get apps") shows both, with pictures and ratings. An app that is in both comes from
Nixpkgs. You never need to know anything about the Nix language.

## pkg

```
pkg search WORDS      find packages
pkg install NAME...   install packages
pkg remove NAME...    remove packages
pkg list              what you installed
pkg info NAME         details about a package
pkg update            update the system and all packages
pkg undo [NUMBER]     go back to the previous version, or to a chosen one
pkg history           all versions you can go back to
pkg clean             free disk space from old versions
```

`-y` skips the question for install, remove, update, undo and clean. Flathub apps have names like
`flathub:org.example.App`.

Only an administrator (a user in the group `wheel`) can change packages; `pkg` asks for the password.

## Versions: why undo always works

Every change makes a new, complete, numbered **version** of the system next to the old ones. Nothing is
overwritten. Going back only switches a link, so it takes a moment and cannot fail halfway.

- `pkg history` lists the versions, `pkg undo 12` goes to number 12.
- An update of the system itself (kernel, base programs) becomes active with the next start. Apps are there
  at once.
- A new system gets three trial starts. If it does not start properly, the PC goes back to the one before by
  itself.
- Your files are never part of a version: undo does not touch them. It also does not cover Flathub apps.

After an update, old versions are removed; the current one, the newest three and one of the system before stay.
`pkg clean` does the same at any time.

## Where things are

| Place | What |
|---|---|
| `/nix/store` | All packages, each in its own folder. Never change anything there |
| `/nix/revive/versions/N` | One complete system |
| `/run/current-system` | The version that is running |
| `/run/current-system/sw/bin` | All programs |

## Programs from elsewhere

- **AppImage and downloaded programs** for ordinary Linux often run as they are, because the usual loader is
  in place. Missing libraries are the most common reason if one does not.
- **Closed programs** such as Steam or Claude Code are in the store, but never installed without asking and
  not offered by the installer.
