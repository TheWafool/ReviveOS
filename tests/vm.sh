#!/bin/bash
# vm.sh start NAME [iso|usb|disk] | run NAME SECONDS 'COMMAND' | login NAME USER PASSWORD | shot NAME FILE.png | keys NAME KEY... | log NAME | stop NAME
# Runs a test PC without a window. Commands go to a root shell on its serial port.
set -u
dir=$HOME/.cache/reviveos/vm; out=$HOME/.cache/reviveos/out; name=$2; d=$dir/$name; mkdir -p "$d"
fw_code=/usr/share/edk2/x64/OVMF_CODE.4m.fd fw_vars=/usr/share/edk2/x64/OVMF_VARS.4m.fd   # On ReviveOS: from qemu
[ -f $fw_code ] || { fw_code=/run/current-system/sw/share/qemu/edk2-x86_64-code.fd; fw_vars=${fw_code%x86_64-code.fd}i386-vars.fd; }
iso=${ISO:-$(ls "$out"/reviveos-*.iso | tail -1)}   # ALONE=1: no internet. CACHE=unsafe: do not wait for the drive, for throwaway disks
mon() { printf '%s\n' "$1" | socat -t1 - "UNIX-CONNECT:$d/mon" > /dev/null; }
case $1 in
start)
  mode=${3:-iso}
  [ -f "$d/disk.qcow2" ] || qemu-img create -q -f qcow2 "$d/disk.qcow2" 24G
  [ -f "$d/vars.fd" ] || cp "$fw_vars" "$d/vars.fd"
  rm -f "$d/serial" "$d/log"
  media=(); uefi=()   # BIOS=1: a PC without UEFI
  [ -n "${BIOS:-}" ] || uefi=(-drive if=pflash,format=raw,readonly=on,file="$fw_code" -drive "if=pflash,format=raw,file=$d/vars.fd")
  case $mode in
    iso) media=(-drive "file=$iso,media=cdrom,readonly=on,if=none,id=cd" -device ide-cd,bus=ide.2,drive=cd,bootindex=1) ;;
    usb) media=(-drive "file=$iso,format=raw,readonly=on,if=none,id=u" -device qemu-xhci -device usb-storage,drive=u,bootindex=1) ;;
  esac
  systemd-run --user --quiet --collect --unit "revive-vm-$name" -p MemoryMax=5G -p CPUWeight=40 -p IOWeight=40 \
    qemu-system-x86_64 -enable-kvm -cpu host -smp 2 -m "${MEM:-2048}" -machine q35,vmport=off -display none -vga std \
    "${uefi[@]}" \
    -drive "file=$d/disk.qcow2,if=none,id=hd,discard=unmap,cache=${CACHE:-writeback}" -device "${DISK:-nvme},drive=hd,serial=test,bootindex=2" \
    ${DRIVE2:+-drive "file=$DRIVE2,if=none,id=d2,format=raw" -device qemu-xhci,id=x2 -device usb-storage,bus=x2.0,drive=d2} ${DRIVE3:+-drive "file=$DRIVE3,if=none,id=d3,format=raw,cache=unsafe" -device qemu-xhci,id=x3 -device "usb-storage,bus=x3.0,drive=d3,bootindex=${BOOT3:-9}"} ${CD2:+-drive "file=$CD2,media=cdrom,readonly=on,if=none,id=cd2" -device ide-cd,bus=ide.3,drive=cd2} "${media[@]}" -netdev "user,id=n0${ALONE:+,restrict=on}" -device "${NET:-e1000e},netdev=n0,id=nic0" -rtc "base=${CLOCK:-utc}" -device virtio-rng-pci \
    -smbios "type=11,value=io.systemd.stub.kernel-cmdline-extra=console=tty0 console=ttyS0 ${EXTRA:-}" \
    -chardev "socket,id=s,path=$d/serial,server=on,wait=off,logfile=$d/log" -serial chardev:s \
    ${SOUND:+-audiodev "wav,id=s0,path=$SOUND" -device ich9-intel-hda -device hda-output,audiodev=s0} -device qemu-xhci,id=xm -device usb-tablet,bus=xm.0 -qmp "unix:$d/qmp,server=on,wait=off" \
    -monitor "unix:$d/mon,server=on,wait=off"
  for _ in $(seq 200); do [ -S "$d/serial" ] && exit 0; sleep 0.1; done
  journalctl --user -u "revive-vm-$name" -n 5 --no-pager -o cat; exit 1 ;;
run)
  python3 - "$d/serial" "$3" "$4" <<'P'
import re, socket, sys, time, uuid
path, limit, command = sys.argv[1], float(sys.argv[2]), sys.argv[3]
tag = uuid.uuid4().hex[:8]
s = socket.socket(socket.AF_UNIX); s.connect(path); s.settimeout(0.5)
end = time.time() + limit; buf = b""
def read():
    global buf
    try:
        d = s.recv(65536)
        if not d: raise SystemExit("the test PC stopped")
        buf += d
    except TimeoutError: pass
ready = False
while not ready and time.time() < end:       # wait for a shell to answer
    s.sendall(f"\recho re''ady-{tag}\r".encode()); t = time.time() + 2
    while time.time() < t and not ready:
        read(); ready = f"ready-{tag}".encode() in buf
if not ready: print(buf.decode(errors="replace")[-1500:]); raise SystemExit("no shell answered in time")
time.sleep(0.3); read(); buf = b""
s.sendall(f"stty cols 160 rows 50; {command}; echo; echo do''ne-{tag}-$?\r".encode())
while time.time() < end:
    read()
    if re.search(rf"done-{tag}-\d+".encode(), buf): break
text = re.sub(r"\x1b\[[0-9;?]*[a-zA-Z]|\r", "", buf.decode(errors="replace"))
print("\n".join(text.split("\n")[1:]).replace(f"done-{tag}-", "exit "))
if time.time() >= end: raise SystemExit("time ran out")
P
  ;;
login)                                       # login NAME USER PASSWORD: ends in a root shell
  python3 - "$d/serial" "$3" "$4" <<'P'
import socket, sys, time
s = socket.socket(socket.AF_UNIX); s.connect(sys.argv[1]); s.settimeout(0.3); buf = b""
def until(words, limit, poke=False):
    global buf
    end = time.time() + limit; last = 0
    while time.time() < end:
        if poke and time.time() - last > 3: s.sendall(b"\r"); last = time.time()
        try: buf += s.recv(65536)
        except TimeoutError: pass
        if any(w in buf for w in words): buf = b""; return
    print(buf.decode(errors="replace")[-1500:]); raise SystemExit(f"never saw {words}")
until([b"login: "], 60, True); s.sendall(sys.argv[2].encode() + b"\r")
until([b"assword"], 10); s.sendall(sys.argv[3].encode() + b"\r")
until([b"$ ", b"> "], 20); s.sendall(b"sudo -i\r")
until([b"password for"], 10); s.sendall(sys.argv[3].encode() + b"\r")
until([b"# "], 10); print("logged in")
P
  ;;
talk)                                        # talk NAME EXPECT SEND [EXPECT SEND]...: \\r is Enter
  python3 - "$d/serial" "${@:3}" <<'P'
import re, socket, sys, time
s = socket.socket(socket.AF_UNIX); s.connect(sys.argv[1]); s.settimeout(0.3); steps = sys.argv[2:]; buf = ""
for want, send in zip(steps[::2], steps[1::2] + [""]):
    end = time.time() + 60
    while want not in buf:
        if time.time() > end: print(buf[-1500:]); raise SystemExit(f"never saw: {want}")
        try: buf += re.sub(r"\x1b\[[0-9;?]*[a-zA-Z]", "", s.recv(65536).decode(errors="replace"))
        except TimeoutError: pass
    print("saw:", want); buf = buf.split(want, 1)[1] if want else buf; time.sleep(0.4)
    s.sendall(send.replace("\\r", "\r").replace("\\x1b", "\x1b").encode())
P
  ;;
net) mon "set_link n0 $3" ;;                 # net NAME off|on
shot) mon "screendump $d/s.ppm"; sleep 0.5; magick "$d/s.ppm" -resize 1000x "$3" ;;
keys) shift 2; for k; do mon "sendkey $k"; sleep 0.12; done ;;
log) sed 's/\x1b\[[0-9;?]*[a-zA-Z]//g' "$d/log" | tail -"${3:-40}" ;;
stop) systemctl --user stop "revive-vm-$name" ;;
esac
