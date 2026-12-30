#!/bin/bash
# break.sh CASE: breaks a copy of the golden install, starts it, and reports whether it comes
# back by itself to a working login. Nothing is typed until then.
cd "$(dirname "$0")/.."; d=$HOME/.cache/reviveos/vm; c=$1; v=b-$c
tests/vm.sh stop "$v" 2>/dev/null; rm -rf "$d/$v"; mkdir -p "$d/$v"; cp "$d/golden/vars.fd" "$d/$v/"
qemu-img create -q -f qcow2 -b "$d/golden/disk.qcow2" -F qcow2 "$d/$v/disk.qcow2"
u=/etc/systemd/system; limit=${LIMIT:-150}
case $c in
  fstab) x='echo "UUID=00000000-dead-beef-0000-000000000000 /mnt/games ext4 defaults 0 2" >> /etc/fstab; echo "oops this" >> /etc/fstab' ;;
  accounts) x=': > /etc/passwd; echo junk > /etc/shadow; rm /etc/group' ;;
  systemd) x='f=$(readlink -f /run/current-system/systemd/lib/systemd/systemd); chattr -i $f 2>/dev/null; cp $f /tmp/x; mount -o remount,rw /nix; rm -f $f; echo broken > $f' ;;
  target) x='ln -sfn /nowhere/nothing.target '$u'/default.target' ;;
  hang) x='mkdir -p '$u'/sysinit.target.wants; printf "[Unit]\nDefaultDependencies=no\nBefore=sysinit.target\n[Service]\nType=oneshot\nTimeoutStartSec=infinity\nExecStart=/run/current-system/sw/bin/sleep infinity\n" > '$u'/mine.service; ln -s '$u'/mine.service '$u'/sysinit.target.wants/' ; limit=230 ;;
  disk) x=true ;;
  network) x='mkdir -p '$u'/NetworkManager.service.d; printf "[Service]\nExecStartPre=/bin/false\n" > '$u'/NetworkManager.service.d/x.conf' ;;
esac
tests/vm.sh start "$v" disk; timeout 60 tests/vm.sh login "$v" sam test1234 > /dev/null || { echo "$c: copy did not start"; exit 1; }
timeout 30 tests/vm.sh run "$v" 25 "sleep 3; ls /nix/revive/good-etc | wc -l; $x; sync; echo broke it" | grep -c 'broke it' > /dev/null
tests/vm.sh stop "$v"; sleep 1
[ "$c" = disk ] && { qemu-img convert -O raw "$d/$v/disk.qcow2" "$d/$v/raw.img"; o=$(sfdisk -J "$d/$v/raw.img" | jq '.partitiontable.partitions[1].start*512'); dd if=/dev/zero of="$d/$v/raw.img" bs=4096 count=1 seek=$(( (o+65536)/4096 )) conv=notrunc status=none; qemu-img convert -O qcow2 "$d/$v/raw.img" "$d/$v/disk.qcow2"; rm "$d/$v/raw.img"; }
t=$(date +%s); tests/vm.sh start "$v" disk
[ "$c" = hang ] && for _ in 1 2 3; do sleep 14; tests/vm.sh stop "$v"; sleep 1; cp "$d/$v/log" "$d/$v/log.hang"; tests/vm.sh start "$v" disk; done
while [ $(( $(date +%s) - t )) -lt $limit ]; do
  if timeout 25 tests/vm.sh login "$v" sam test1234 2>/dev/null | grep -q 'logged in'; then
    echo "== $c: BACK after $(( $(date +%s) - t )) s"
    timeout 40 tests/vm.sh run "$v" 35 'sleep 4; for i in 1 2 3 4 5 6 7 8; do systemctl is-system-running | grep -q running && break; sleep 2; done; systemctl is-system-running; cat /var/lib/revive/last-repair.txt; find /etc/revive/set-aside -type f -o -type l 2>/dev/null | head; ls /nix/revive' | grep -v '^$' | head -20; tests/vm.sh stop "$v"; exit 0
  fi
done
echo "== $c: NOT BACK after $limit s"; tests/vm.sh shot "$v" "$d/$v.png"; tests/vm.sh log "$v" 12 | cut -c1-150; exit 1
