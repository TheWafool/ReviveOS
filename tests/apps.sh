#!/bin/bash
# apps.sh install|open OUT_DIR [PACKAGE...]: a home PC with every desktop app the installer offers. open: starts each one
# in the desktop and photographs it. A big download (about 6 GB), kept by tests/mirror.py.
cd "$(dirname "$0")/.."; V=tests/vm.sh; n=apps; d=$HOME/.cache/reviveos/vm/$n; export CACHE=unsafe; what=$1; o=$2; shift 2
all=$(awk -F'|' '/^=/{on=($2 ~ /home/)} on && /^[+-] /{sub(/^[+-] /,"",$1); gsub(/ +$/,"",$1); print $1}' revive/src/extras.txt)
case $what in
install)
  $V stop $n 2>/dev/null; rm -rf "$d"; mkdir -p "$d"; qemu-img create -q -f qcow2 "$d/disk.qcow2" 70G; MEM=3072 $V start $n iso
  list=$(printf '%s\n' $all | jq -R . | jq -cs .)
  timeout 5400 $V run $n 5390 "mkdir -p /etc/revive; echo 'mirror = http://10.0.2.2:8098' >> /etc/revive/revive.conf; echo '{\"disk\":\"/dev/nvme0n1\",\"space\":\"whole\",\"hostname\":\"revive\",\"user\":\"sam\",\"password\":\"test1234\",\"server\":\"http://10.0.2.2:8099/server\",\"extras\":$list}' > /run/a.json; time revive setup --answers /run/a.json 2>&1 | tail -6" | tail -12; $V stop $n ;;
open)
  mkdir -p "$o"; if ! systemctl --user is-active -q revive-vm-$n; then MEM=4096 $V start $n disk; sleep 25; fi; tests/desk.sh $n || exit 1
  for p in ${*:-$all}; do
    [[ $p = revive-* ]] && continue
    python3 tests/mouse.py $n $((RANDOM % 900 + 100)),700   # or the PC locks itself after 10 minutes
    c=$(jq -r --arg p "$p" 'select(.n==$p) | .m // (.n | split(".") | last)' ~/.cache/reviveos/out/packages.jsonl | head -1); case $p in thunderbird*) c=thunderbird ;; syncthing|tailscale) continue ;; esac
    r=$(timeout $((${WAIT:-12} + 15)) $V run $n $((${WAIT:-12} + 12)) "systemd-run -q --user -M sam@ --collect --unit t-app /run/current-system/sw/bin/bash -lc \"exec $c\"; sleep ${WAIT:-12}; systemctl --user -M sam@ is-active t-app" | rg -o '^(active|inactive|failed|activating).*|.*(not found|No such).*' | head -1)
    $V shot $n "$o/${p##*.}.png"; echo "$p ($c): ${r:-?}"
    timeout 20 $V run $n 15 'journalctl _UID=1000 -n 200 --since -40s -o cat 2>/dev/null | grep -iE "error|cannot|fatal" | head -2 | cut -c1-160; systemctl --user -M sam@ stop t-app 2>/dev/null; pkill -u sam -f /nix/store/.*soffice; sleep 1' | sed '/^exit/d;/^$/d;s/^/    /'
  done ;;
esac
