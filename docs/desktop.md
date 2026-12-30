# The desktop

## Keys

| Key | What it does |
|---|---|
| Super | Start menu; type to search |
| Pause, Super+Esc | Choke key (`revive docs choke`) |
| Super+Enter | Terminal. Super+Shift+Enter: the simple fallback terminal |
| Super+E | Files |
| Super+L | Lock |
| Super+D | Show the desktop |
| Super+Left, Right | Half of the screen |
| Super+Up, Down | Maximize, minimize |
| Super+1 to 4 | Go to a desktop. With Shift: send the window there |
| Print | Picture of the screen. With Shift: of an area |
| Alt+Tab | Next window |

## Making it yours

- **Taskbar:** right-click it and choose "Edit taskbar". Drag widgets in, out and around. There are ready-made
  bars to start from.
- **Desktop:** right-click it to add widgets (clock, month, notes, load, addons) or change the wallpaper.
- **Addons:** write your own widgets in Lua; see `revive docs addons`.
- **Another desktop:** any one from Nixpkgs can be installed.

## Our own apps

Files, Terminal, Control Center and the store always come with the desktop. Three groups are a choice, in
the installer or later:

| Package | What it brings |
|---|---|
| `revive-games` | Chess, Solitaire, FreeCell, Spider, Hearts, Minesweeper, pinball, blackjack, poker |
| `revive-music` | Music player and internet radio |
| `revive-accessories` | Calculator, Paint, sound recorder |

- **Files opens files** with the app that knows them. Right-click a file to choose another one.
- **Music** plays MP3, FLAC, Ogg, Opus, M4A and WAV from `~/Music`. It goes on when the window is closed; the media
  keys work.
- **Paint** keeps a picture that was not saved and shows it again next time.
- **Sound recorder** puts recordings into `~/Recordings`.

## Where settings are

| Place | What |
|---|---|
| `~/.config/revive/` | Desktop, taskbar and own apps |
| `~/.local/share/revive/addons/` | Your addons |
| `~/.local/state/revive/` | What the apps remember, such as the last song |

If the desktop looks wrong after a change, move `~/.config/revive` away and log in again: it starts with the
default.
