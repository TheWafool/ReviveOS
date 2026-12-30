#!/bin/bash
# try.sh [fresh]: opens the ISO in a window with its own practice disk, which is kept between
# runs. "fresh" starts over with an empty one.
d=$HOME/.cache/reviveos/vm/yours; mkdir -p "$d"
fw_code=/usr/share/edk2/x64/OVMF_CODE.4m.fd fw_vars=/usr/share/edk2/x64/OVMF_VARS.4m.fd   # On ReviveOS: from qemu
[ -f $fw_code ] || { fw_code=/run/current-system/sw/share/qemu/edk2-x86_64-code.fd; fw_vars=${fw_code%x86_64-code.fd}i386-vars.fd; }
[ "${1:-}" = fresh ] && rm -f "$d/disk.qcow2" "$d/vars.fd"
[ -f "$d/disk.qcow2" ] || qemu-img create -q -f qcow2 "$d/disk.qcow2" 40G
[ -f "$d/vars.fd" ] || cp "$fw_vars" "$d/vars.fd"
iso=$(ls "$HOME"/.cache/reviveos/out/reviveos-*.iso | tail -1)
view=gtk,zoom-to-fit=off; qemu-system-x86_64 -display help | grep -qx gtk || view=sdl
exec systemd-run --user --quiet --collect --unit revive-try -p MemoryMax=5G -p CPUWeight=60 \
  -E WAYLAND_DISPLAY="$WAYLAND_DISPLAY" -E DISPLAY="$DISPLAY" -E XDG_RUNTIME_DIR="$XDG_RUNTIME_DIR" \
  qemu-system-x86_64 -name "ReviveOS (practice)" -enable-kvm -cpu host -smp 2 -m 3072 -machine q35 -vga std -display "$view" \
  -drive if=pflash,format=raw,readonly=on,file="$fw_code" -drive "if=pflash,format=raw,file=$d/vars.fd" \
  -drive "file=$d/disk.qcow2,if=none,id=hd,discard=unmap" -device nvme,drive=hd,serial=practice \
  -drive "file=$iso,media=cdrom,readonly=on" -nic user,model=e1000e -device virtio-rng-pci \
  -monitor "unix:$d/mon,server=on,wait=off"
