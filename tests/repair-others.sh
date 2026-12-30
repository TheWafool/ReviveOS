#!/bin/bash
# repair-others.sh arch|debian|windows: takes a real system, breaks its start, repairs it with the kit, starts it.
# Needs ~/.cache/reviveos/images/{arch,debian}.qcow2 or windows.iso, and tests/kit.sh source.
cd "$(dirname "$0")/.."; n=ro-$1; d=$HOME/.cache/reviveos/vm/$n; i=$HOME/.cache/reviveos/images; k=$HOME/.cache/reviveos/vm/kit; V=tests/vm.sh
$V stop $n 2>/dev/null; rm -rf "$d"; mkdir -p "$d"
net='for i in $(seq 20); do ip r | grep -q default && break; sleep 1; done'
new="$net; busybox wget -q -O /run/r http://10.0.2.2:8099/revive-test && chmod +x /run/r && rm -f /bin/revive && cp /run/r /bin/revive"
case $1 in
arch|debian)
  cp --reflink=auto "$k/source.img" "$d/source.img"
  qemu-img create -q -f qcow2 -b "$i/$1.qcow2" -F qcow2 "$d/disk.qcow2"; [ "$1" = arch ] && EXTRA_FS=btrfs
  MEM=2500 DRIVE2=$d/source.img $V start $n iso
  # Broken on purpose: no boot loader, no initramfs, no kernel copy (Arch), a drive in fstab that does not exist, a leftover lock.
  timeout 280 $V run $n 270 "$new; revive kit list; p=\$(revive kit list | grep Linux | head -1 | cut -d: -f1); mkdir -p /run/b; mount \$p /run/b; ls /run/b/boot /run/b/efi; for f in /dev/nvme0n1p*; do [ \"\$(blkid -o value -s TYPE \$f)\" = vfat ] && mkdir -p /run/e && mount \$f /run/e && rm -rf /run/e/EFI/*/*.efi /run/e/EFI/*/*.EFI && ls -R /run/e | head -20 && umount /run/e; done
dd if=/dev/zero of=/dev/nvme0n1 bs=440 count=1 conv=notrunc 2>/dev/null; rm -f /run/b/boot/initr* /run/b/boot/grub/grub.cfg; [ -d /run/b/var/lib/pacman ] && { rm -f /run/b/boot/vmlinuz*; touch /run/b/var/lib/pacman/db.lck; }; echo 'UUID=11111111-2222-3333-4444-555555555555 /games ext4 defaults 0 2' >> /run/b/etc/fstab; umount /run/b; sync; echo BROKEN; SECONDS=0; revive kit fix \$p 2>&1 | while read -r l; do echo \"\$SECONDS s: \$l\"; done" | cut -c1-220
  $V stop $n; sleep 1; MEM=1500 $V start $n disk; sleep "${2:-35}"; $V shot $n "$d/after.png"; $V log $n 12 | cut -c1-160 ;;
windows)   # needs vm/winbase, a Windows installed there and shut down
  qemu-img create -q -f qcow2 -b "$HOME/.cache/reviveos/vm/winbase/disk.qcow2" -F qcow2 "$d/disk.qcow2"; cp --reflink=auto "$k/source.img" "$d/source.img"
  export CACHE=unsafe; MEM=2500 DRIVE2=$d/source.img $V start $n iso
  # Broken on purpose: an empty boot list, a cut boot file, no fallback, and the firmware's entry is not there in a new PC.
  timeout 170 $V run $n 160 "$new; revive kit list; p=\$(revive kit list | grep Windows | head -1 | cut -d: -f1); mkdir -p /run/e; for f in /dev/nvme0n1p*; do [ \"\$(blkid -o value -s TYPE \$f)\" = vfat ] && mount \$f /run/e; done; ls /run/e/EFI /run/e/EFI/Microsoft/Boot | head -20; : > /run/e/EFI/Microsoft/Boot/BCD; head -c 5000 /dev/zero > /run/e/EFI/Microsoft/Boot/bootmgfw.efi; rm -rf /run/e/EFI/Boot; umount /run/e; sync; echo BROKEN; SECONDS=0; revive kit fix \$p 2>&1 | while read -r l; do echo \"\$SECONDS s: \$l\"; done; efibootmgr | tail -4" | cut -c1-220
  $V stop $n; sleep 1; MEM=4096 $V start $n disk; sleep "${2:-60}"; $V shot $n "$d/after.png" ;;
esac
