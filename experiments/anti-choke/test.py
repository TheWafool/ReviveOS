#!/usr/bin/env python3
"""Does pausing a RAM hog and compressing its memory keep a desktop responsive?

A fake desktop (probe) and a RAM hog share one 2 GB cgroup, so they choke each
other without choking the PC. The probe ticks every 16 ms, touching random pages
of a file mapping and of its own RAM, and records how long each tick took.
"""
import json, mmap, os, random, subprocess, sys, time

MB = 1 << 20
PAGE = 4096
SLICE = "revivetest.slice"
BOX_MAX, SWAP_MAX = "2G", "4G"
FILE_MB, ANON_MB, HOG_MB = 300, 200, 4000
QUIET_S, CHOKE_S, RESUME_S = 3, 11, 3
STALL_TRIGGER = 0.10          # share of time stalled on memory
WINDOW_S = 0.5


def probe(data_file, out):
    f = open(data_file, "rb")
    files = mmap.mmap(f.fileno(), 0, prot=mmap.PROT_READ)
    anon = mmap.mmap(-1, ANON_MB * MB)
    for off in range(0, ANON_MB * MB, MB):
        anon[off:off + MB] = os.urandom(MB)
    for off in range(0, len(files), PAGE):
        files[off]
    with open(out, "w", buffering=1) as log:
        while True:
            start = time.monotonic()
            for _ in range(40):
                files[random.randrange(len(files) // PAGE) * PAGE]
                anon[random.randrange(ANON_MB * MB // PAGE) * PAGE]
            took = time.monotonic() - start
            log.write(f"{start} {took * 1000:.3f}\n")
            time.sleep(max(0, 0.016 - took))


def hog(out):
    if os.fork():                 # two processes, half the RAM each
        out += ".2"
    mem = mmap.mmap(-1, HOG_MB // 2 * MB)
    for i in range(HOG_MB // 2):       # each page: 1 KB random, 3 KB zeros
        rnd = os.urandom(256 * 1024)
        mem[i * MB:(i + 1) * MB] = b"".join(
            rnd[k * 1024:(k + 1) * 1024] + bytes(3072) for k in range(256))
        if i % 16 == 0:
            open(out, "w").write(f"fill {i}")
    loops = 0
    while True:
        for off in range(0, HOG_MB // 2 * MB, PAGE):
            mem[off] = loops & 255
            if off % (64 * MB) == 0:
                open(out, "w").write(f"{loops} {off}")
        loops += 1


def sc(*args, check=True):
    return subprocess.run(["systemctl", "--user", *args], check=check,
                          capture_output=True, text=True).stdout.strip()


def spawn(unit, args, *props):
    subprocess.run(["systemd-run", "--user", "--quiet", "--collect", f"--slice={SLICE}",
                    f"--unit={unit}", *props, sys.executable, os.path.abspath(__file__), *args],
                   check=True)
    return "/sys/fs/cgroup" + sc("show", "-P", "ControlGroup", unit)


def read(path):
    with open(path) as f:
        return f.read()


def stall_us(cg):
    return int(read(cg + "/memory.pressure").splitlines()[0].split("total=")[1])


def mem_mb(cg):
    return int(read(cg + "/memory.current")) // MB


def refaults(cg):
    """File pages thrown out and then read back from disk."""
    return int(next(l for l in read(cg + "/memory.stat").splitlines()
                    if l.startswith("workingset_refault_file")).split()[1])


def drop_cache(path):
    """Forget cached pages, so the probe's reads are charged to the box."""
    fd = os.open(path, os.O_RDONLY)
    os.posix_fadvise(fd, 0, 0, os.POSIX_FADV_DONTNEED)
    os.close(fd)


def stats(ticks, a, b):
    lat = sorted(ms for t, ms in ticks if a <= t < b)
    if not lat:
        return {"ticks": 0}
    return {"ticks": len(lat), "median_ms": lat[len(lat) // 2],
            "p99_ms": lat[int(len(lat) * .99)], "worst_ms": lat[-1],
            "over_100ms": sum(x > 100 for x in lat)}


def scenario(name, tmp, guard=False, reserve=False):
    ticks_file, hog_file = f"{tmp}/{name}.ticks", f"{tmp}/{name}.hog"
    res = {}
    drop_cache(f"{tmp}/data")
    try:
        props = [f"--property=MemoryLow={FILE_MB + ANON_MB + 60}M"] if reserve else []
        probe_cg = spawn("revivetest-probe", ["probe", f"{tmp}/data", ticks_file], *props)
        box = os.path.dirname(probe_cg)
        sc("set-property", "--runtime", SLICE, f"MemoryMax={BOX_MAX}", f"MemorySwapMax={SWAP_MAX}")
        assert read(box + "/memory.max").strip() == str(2 << 30), "box limit not applied"
        while not (os.path.exists(ticks_file) and os.path.getsize(ticks_file)):
            time.sleep(0.1)
        t_quiet = time.monotonic()
        time.sleep(QUIET_S)
        res["probe_mb_before_hog"] = mem_mb(probe_cg)
        assert res["probe_mb_before_hog"] > (FILE_MB + ANON_MB) * 0.9, \
            "probe's file is not charged to the box (is the data on tmpfs?)"
        refaults_before = refaults(probe_cg)
        t_hog = time.monotonic()
        hog_cg = spawn("revivetest-hog", ["hog", hog_file])
        paused = None
        samples = [(time.monotonic(), stall_us(box))]
        while time.monotonic() - t_hog < CHOKE_S:
            time.sleep(0.05)
            now = time.monotonic()
            samples = [s for s in samples if now - s[0] <= WINDOW_S] + [(now, stall_us(box))]
            span = now - samples[0][0]
            if guard and paused is None and span > WINDOW_S / 2 and \
                    (samples[-1][1] - samples[0][1]) / 1e6 / span > STALL_TRIGGER:
                open(hog_cg + "/cgroup.freeze", "w").write("1")
                paused = time.monotonic()
                before = mem_mb(hog_cg)
                try:
                    open(hog_cg + "/memory.reclaim", "w").write("1G")
                except OSError as e:
                    res["reclaim_note"] = str(e)
                res["reclaim_s"] = round(time.monotonic() - paused, 2)
                res["hog_mb_before_after"] = [before, mem_mb(hog_cg)]
        t_end = time.monotonic()
        res["probe_mb_at_end"] = mem_mb(probe_cg)
        res["probe_disk_rereads"] = refaults(probe_cg) - refaults_before
        if paused:
            res["paused_after_hog_start_s"] = round(paused - t_hog, 2)
            old = read(hog_file) if os.path.exists(hog_file) else ""
            open(hog_cg + "/cgroup.freeze", "w").write("0")
            time.sleep(RESUME_S)
            res["hog_alive_after_resume"] = sc("is-active", "revivetest-hog", check=False)
            res["hog_progressed"] = (read(hog_file) if os.path.exists(hog_file) else "") != old
        else:
            res["hog_alive"] = sc("is-active", "revivetest-hog", check=False)
        ticks = [tuple(map(float, l.split())) for l in read(ticks_file).splitlines()
                 if len(l.split()) == 2]
        res["quiet"] = stats(ticks, t_quiet, t_hog)
        if paused:
            res["hog_before_pause"] = stats(ticks, t_hog, paused)
            res["first_second_after_pause"] = stats(ticks, paused, paused + 1)
            res["rest_after_pause"] = stats(ticks, paused + 1, t_end)
            slow = [t + ms / 1000 - paused for t, ms in ticks if paused <= t < t_end and ms > 100]
            res["last_slow_tick_after_pause_s"] = round(max(slow), 2) if slow else None
        else:
            res["hog_running"] = stats(ticks, t_hog, t_end)
    finally:
        sc("kill", "-s", "KILL", "revivetest-hog", "revivetest-probe", check=False)
        sc("stop", "revivetest-hog", "revivetest-probe", SLICE, check=False)
        time.sleep(1)
    return res


def main(tmp):
    avail = int(next(l for l in read("/proc/meminfo").splitlines()
                     if l.startswith("MemAvailable")).split()[1]) // 1024
    if avail < 8000:
        sys.exit(f"only {avail} MB available, need 8000: not running")
    os.makedirs(tmp, exist_ok=True)
    data = f"{tmp}/data"
    if not os.path.exists(data) or os.path.getsize(data) != FILE_MB * MB:
        with open(data, "wb") as f:
            for _ in range(FILE_MB):
                f.write(os.urandom(MB))
            f.flush()
            os.fsync(f.fileno())
    out = {"unprotected": scenario("unprotected", tmp),
           "pause_and_compress": scenario("pause", tmp, guard=True),
           "reserved_ram_only": scenario("reserve", tmp, reserve=True)}
    print(json.dumps(out, indent=1))


if __name__ == "__main__":
    {"probe": probe, "hog": hog, "run": main}[sys.argv[1]](*sys.argv[2:])
