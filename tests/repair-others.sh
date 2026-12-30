#!/bin/bash
# repair-others.sh arch|debian|windows: takes a real system, breaks its start, repairs it with the kit, starts it.
# Needs ~/.cache/reviveos/images/{arch,debian}.qcow2 or windows.iso, and tests/kit.sh source.
cd "$(dirname "$0")/.."; n=ro-$1; d=$HOME/.cache/reviveos/vm/$n; i=$HOME/.cache/reviveos/images; k=$HOME/.cache/reviveos/vm/kit; V=tests/vm.sh
$V stop $n 2>/dev/null; rm -rf "$d"; mkdir -p "$d"
net='for i in $(seq 20); do ip r | grep -q default && break; sleep 1; done'
new="$net; busybox wget -q -O /run/r http://10.0.2.2:8099/revive-test && chmod +x /run/r && rm -f /bin/revive && cp /run/r /bin/revive"
case $1 in
arch|debian)
  qemu-img create -q -f qcow2 -b "$i/$1.qcow2" -F qcow2 "$d/disk.qcow2" 10G; [ "$1" = arch ] && EXTRA_FS=btrfs
  MEM=2500 DRIVE2=$k/source.img $V start $n iso
  # Broken on purpose: no boot loader, no initramfs, no kernel copy (Arch), a drive in fstab that does not exist, a leftover lock.
  timeout 280 $V run $n 270 "$new; revive kit list; p=\$(revive kit list | grep Linux | head -1 | cut -d: -f1); mkdir -p /run/b; mount \$p /run/b; ls /run/b/boot /run/b/efi; find /run/b/boot /run/b/efi -iname '*.efi' -delete; for f in /dev/nvme0n1p*; do [ \$(blkid -o value -s TYPE \$f) = vfat ] && mkdir -p /run/e && mount \$f /run/e && rm -rf /run/e/EFI/*/*.efi && ls -R /run/e | head -20 && umount /run/e; done
dd if=/dev/zero of=/dev/nvme0n1 bs=440 count=1 conv=notrunc 2>/dev/null; rm -f /run/b/boot/initr* /run/b/boot/grub/grub.cfg; [ -d /run/b/var/lib/pacman ] && { rm -f /run/b/boot/vmlinuz*; touch /run/b/var/lib/pacman/db.lck; }; echo 'UUID=11111111-2222-3333-4444-555555555555 /games ext4 defaults 0 2' >> /run/b/etc/fstab; umount /run/b; sync; echo BROKEN; time revive kit fix \$p" | cut -c1-220
  $V stop $n; sleep 1; MEM=1500 $V start $n disk; sleep "${2:-35}"; $V shot $n "$d/after.png"; $V log $n 12 | cut -c1-160 ;;
esac
