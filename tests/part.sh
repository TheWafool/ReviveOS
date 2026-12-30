#!/bin/bash
# part.sh: a disk with other systems on it. ReviveOS with the desktop replaces partition 4; the others must not change.
cd "$(dirname "$0")/.."; d=$HOME/.cache/reviveos/vm/part; V=tests/vm.sh; $V stop part 2>/dev/null; rm -rf "$d"; mkdir -p "$d"
qemu-img create -q -f qcow2 "$d/disk.qcow2" 60G; MEM=4096 $V start part iso
sums='for n in 1 2 3; do dd if=/dev/nvme0n1p$n bs=1M count=300 2>/dev/null | sha256sum | cut -c1-24; done; sfdisk -d /dev/nvme0n1 | grep "p[123] "'
timeout 100 $V run part 95 "printf 'label: gpt\nsize=1GiB, type=U\nsize=20GiB, type=L\nsize=16MiB\nsize=30GiB\n' | sfdisk -q /dev/nvme0n1; sleep 1; mkfs.fat -F32 /dev/nvme0n1p1 >/dev/null; mkfs.btrfs -q /dev/nvme0n1p2; mkdir -p /run/x; mount -t btrfs /dev/nvme0n1p2 /run/x; dd if=/dev/urandom of=/run/x/photos bs=1M count=200 2>/dev/null; umount /run/x; sync; ($sums) > /run/before; cat /run/before; mkdir -p /etc/revive; echo 'mirror = http://10.0.2.2:8098' >> /etc/revive/revive.conf"
timeout 900 $V run part 880 "echo '{\"disk\":\"/dev/nvme0n1\",\"space\":{\"part\":4},\"hostname\":\"revive\",\"user\":\"sam\",\"password\":\"test1234\",\"server\":\"http://10.0.2.2:8099/server\",\"extras\":[\"revive-desktop\",\"fish\",\"btop\"]}' > /run/a.json; revive setup --answers /run/a.json 2>&1 | tail -4; ($sums) > /run/after; grep -q e3b0c44298fc /run/after && echo TEST BROKEN: nothing was read; cmp /run/before /run/after && echo OTHERS UNCHANGED; sfdisk -d /dev/nvme0n1 | tail -5" | tail -14
$V stop part; sleep 1; MEM=4096 $V start part disk; sleep 40; $V shot part "$d/login.png"
