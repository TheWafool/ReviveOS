# When the PC gets stuck

## The choke key

**Pause** (often next to Print Screen), or **Super+Esc**:

| Press | What happens |
|---|---|
| Once | Every app is paused, and a list shows which ones use the most memory. You choose what goes on |
| Twice | The greedy ones are closed, the rest goes on |
| Hold for two seconds | Every app is closed |

It works even when the screen does not react any more, because a small service reads the keyboards itself. The
desktop, the music and your files are not affected. A paused app loses nothing; a closed one loses what was not saved.

## What happens by itself

The guard watches how long programs wait for memory. When the PC would get stuck:

1. Apps in the background are squeezed: memory they do not use right now moves into compressed swap.
2. If that is not enough, the greediest background app is paused. A message tells you, and it goes on when there is
   room again.
3. The app you are using comes last.
4. Only when memory and swap are both full, something has to be closed: the largest app in the background.

The taskbar and window manager have memory, processor and disk time reserved, so they answer during all this.

## Good to know

- Only programs in a group of their own can be handled one by one. Everything started from the start menu, the
  taskbar or Files gets one. What you start inside a terminal belongs to that terminal.
- For scripts: `revive choke pause-all`, `continue-all`, `end-greedy`, `end-all`.
- Swap lives in memory and is compressed, as large as the memory itself. It does not wear out the drive.
