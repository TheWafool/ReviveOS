#!/bin/bash
# offscreen.sh NAME SECONDS COMMAND...
# Runs an app on an invisible KWin desktop in a sandbox with its own home,
# runtime folder, /tmp, /dev/shm and process list. Takes a screenshot every 20 s.
set -u
base=$HOME/.cache/revive-nix; name=$1; secs=$2; shift 2
home=$base/home-$name; out=$base/shots-$name; mkdir -p "$home" "$out"
cat > "$home/.inner.sh" <<'I'
#!/bin/bash
name=$1; secs=$2; out=$3; shift 3
"$@" > "$out/app.log" 2>&1 &
app=$!
for ((t = 20; t <= secs; t += 20)); do
  sleep 20
  timeout 15 spectacle -b -n -f -o "$out/$(printf %03d $t).png" 2>/dev/null
  kill -0 $app 2>/dev/null && s=running || s=exited
  [ $s = exited ] && echo "t=$t exited" && break
  echo "t=$t $s procs=$(ls -d /proc/[0-9]* | wc -l) home=$(du -sm "$HOME" | cut -f1)MB"
done
ps -eo rss,comm --sort=-rss | head -12
for p in $(ls /proc | grep -E '^[0-9]+$'); do
  grep -hoE '/[^ ]*(libgallium|libvulkan_(intel|radeon)|iris_dri|radeonsi_dri)[^ ]*' /proc/$p/maps 2>/dev/null
done | sort | uniq -c
kill 0
I
printf '#!/bin/bash\nexec "$HOME/.inner.sh" %q %q /mnt %s\n' "$name" "$secs" "$(printf '%q ' "$@")" > "$home/.run.sh"
chmod +x "$home/.inner.sh" "$home/.run.sh"
exec systemd-run --user --scope --quiet -p MemoryHigh=4G -p MemoryMax=5G -p CPUWeight=20 -p IOWeight=20 \
  bwrap --dev-bind / / --overlay-src /etc --tmp-overlay /etc --symlink /usr/share/zoneinfo /etc/zoneinfo \
    --bind "$home" "$HOME" --bind "$out" /mnt --tmpfs /tmp --tmpfs /dev/shm \
    --perms 0700 --tmpfs "/run/user/$UID" --proc /proc --unshare-pid --unshare-ipc --die-with-parent \
    --unsetenv WAYLAND_DISPLAY --unsetenv DISPLAY --unsetenv DBUS_SESSION_BUS_ADDRESS --unsetenv XAUTHORITY \
    --setenv KWIN_SCREENSHOT_NO_PERMISSION_CHECKS 1 --setenv NIXPKGS_ALLOW_UNFREE 1 --chdir "$HOME" \
  sh -c 'mkdir -m 1777 /tmp/.X11-unix; exec dbus-run-session timeout -k 5 "$1" kwin_wayland --virtual --xwayland --no-lockscreen --width 1280 --height 800 --exit-with-session "$2"' \
  _ $((secs + 60)) "$HOME/.run.sh"
