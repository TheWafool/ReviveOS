# Anti-choke test, 2026-12-29

One run per case on an i5-7400 with a 7200 rpm hard disk and zram swap. A fake desktop (500 MB) and a hog (4 GB) shared a 2 GB box for 11 s. The desktop should tick every 16 ms.

| Case | Ticks in 11 s | Worst tick | Pages reread from disk |
|---|---|---|---|
| Unprotected | 102 | 4256 ms | 103,955 |
| Pause the hog and compress 1 GB of it | 659 | 326 ms before the pause, 49 ms after | 3,968 |
| Reserve the desktop's RAM, pause nothing | 679 | 0.5 ms | 0 |

- The hog was paused 1.67 s after it started, and survived pausing and resuming.
- Compressing 1 GB took 2.3 s.
- With the data on tmpfs the choke did not appear (worst tick 13 ms), so the freezes come from rereading files from disk, not from compressed swap.

Limits: a simulated desktop, not KDE or a GPU, and a single run.

Run: `python3 test.py run ~/.cache/revive-anti-choke` (about a minute; the folder must be on a real disk).
