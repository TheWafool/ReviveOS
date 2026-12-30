#!/bin/bash
# build.sh [OUT_DIR]: builds the Revive program, the signed catalog and the ISO.
# FAST=1 compresses less, for a test ISO that is ready much sooner but larger.
# CATALOG_ONLY=1 stops before the ISO, for `pkg update` in a test PC.
# Needs what tools/setup.sh gets, and the programs listed as `devtools` in tools/base.nix.
set -euo pipefail
cd "$(dirname "$0")/.."; . tools/own.sh
out=$(realpath -m "${1:-$HOME/.cache/reviveos/out}"); mkdir -p "$out"
nixpkgs=${NIXPKGS:-$HOME/.cache/reviveos/nixpkgs}
url=$(cat tools/nixpkgs.url)
key=${KEY:-$HOME/.config/reviveos/catalog-key.pem}
if [ -z "${INSIDE:-}" ]; then
python3 tests/extras.py | tail -1   # stops here if the installer offers something that is not free or not there
nix-instantiate --eval --strict --json tools/base.nix --argstr nixpkgs "$nixpkgs" > "$out/base.json"
nix-store -r $(jq -r '[.base,.rescue|to_entries[].value]+.tools|flatten|unique[]' "$out/base.json") --add-root "$out/roots/build" > /dev/null 2>"$out/fetch.log" || { tail -5 "$out/fetch.log"; exit 1; }
fi
inside "$@"
for t in $(jq -r '.tools[]' "$out/base.json"); do PATH=$t/bin:$PATH; done
rm -rf "$out/keymaps"; mkdir -p "$out/keymaps"
for k in $(grep -v '^#' revive/src/keyboards.txt | cut -d'|' -f1); do loadkeys -q -u -b "$k" > "$out/keymaps/$k.bmap"; done
# GRUB, for PCs without UEFI: one program for disks and one for the ISO, with bios.cfg inside.
grub=$(jq -r '.tools[0]' "$out/base.json")/lib/grub/i386-pc; rm -rf "$out/bios"; mkdir -p "$out/bios"
grub-script-check revive/bios.cfg
tar -C revive --format=ustar --owner=0 --group=0 --mtime=@0 -cf "$out/bios/mem.tar" bios.cfg
for kind in i386-pc:core.img i386-pc-eltorito:cd.img; do
  { [ "$kind" = i386-pc:core.img ] || echo 'set disk=cd'; echo 'normal (memdisk)/bios.cfg'; } > "$out/bios/early.cfg"
  grub-mkimage -O "${kind%:*}" -d "$grub" -p / -c "$out/bios/early.cfg" -m "$out/bios/mem.tar" -o "$out/bios/${kind#*:}" \
    biosdisk part_gpt part_msdos fat iso9660 memdisk tar normal test regexp true echo sleep loadenv smbios \
    loopback linux chain halt minicmd ls configfile vbe vga video_bochs video_cirrus all_video
done
cp "$grub/boot.img" "$grub/boot_hybrid.img" "$out/bios/"
musl=$(jq -r '.tools[-1]' "$out/base.json")
export CC_x86_64_unknown_linux_musl=$musl/bin/musl-gcc CFLAGS_x86_64_unknown_linux_musl="-U_FORTIFY_SOURCE -D_FORTIFY_SOURCE=0"
cargo build -q --release --target x86_64-unknown-linux-musl -p revive
cargo build -q --release -p mkiso
tool=target/x86_64-unknown-linux-musl/release/revive
ls -la "$tool" | awk '{print "revive program:", $5, "bytes"}'
catalog=$(target/release/mkiso catalog "$out/base.json" "$out/packages.jsonl" "$url" "${DATE:-$(date -u +%F)}" "$key" "$tool" "$out/server")
[ -n "${CATALOG_ONLY:-}" ] && exit
packed=()   # OFFLINE="home server": also ISOs that need no internet
for e in ${OFFLINE:-}; do python3 tools/offline.py "$e" "$out/packed/$e"; packed+=("$out/packed/$e"); done
target/release/mkiso iso "$out/base.json" "$catalog" "$tool" "$out" ${packed[@]+"${packed[@]}"}
