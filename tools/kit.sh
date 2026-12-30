#!/bin/bash
# kit.sh: puts everything for the repair stick into ~/.cache/reviveos/kit/stick. The ISO must be built before.
# Nothing here touches a USB stick; tools/kit-to-stick.sh does that.
set -euo pipefail; cd "$(dirname "$0")/.."; here=$PWD
out=$HOME/.cache/reviveos/out; k=$HOME/.cache/reviveos/kit; nixpkgs=${NIXPKGS:-$HOME/.cache/reviveos/nixpkgs}; export PATH=$HOME/.nix-profile/bin:$PATH
nix-instantiate --eval --strict --json tools/kit.nix --argstr nixpkgs "$nixpkgs" > "$k/kit.json"; j() { jq -r "$1" "$k/kit.json"; }
nix-store -r $(j '.tools[],.glibc,.cacert,.memtest,.grub') --add-root "$out/roots/kit" > /dev/null 2>&1
for t in $(jq -r '.tools[]' "$out/base.json"); do PATH=$PATH:$t/bin; done
s=$k/stick; mkdir -p "$s/revive-kit/ai" "$s/ventoy/theme" "$s/Files"
# The tools, packed. They are only read from the stick when they are used.
id=$(cat "$k/kit.json" tools/kit/bcd-sys | sha256sum | cut -c1-16)
if [ "$(cat "$k/tools.id" 2>/dev/null)" != "$id" ]; then
  r=$k/root; chmod -R u+w "$r" 2>/dev/null || true; rm -rf "$r"; mkdir -p "$r/store" "$r/bin"
  cp -a --reflink=auto $(nix-store -qR $(j '.tools[],.glibc,.cacert')) "$r/store/"
  for t in $(j '.tools[]'); do for f in "$t"/bin/* "$t"/sbin/*; do [ -e "$f" ] && [ ! -L "$r/bin/$(basename "$f")" ] && ln -s "$f" "$r/bin/"; done; done
  ln -s "$(j .glibc)/lib/ld-linux-x86-64.so.2" "$r/loader"; ln -s "$(j .cacert)/etc/ssl/certs/ca-bundle.crt" "$r/ca-bundle.crt"
  mkdir "$r/ventoy" "$r/bcd-sys"; tar xzf "$(j .ventoy)" -C "$r/ventoy" --strip-components=2
  cp -r "$k"/src/BCD-SYS/{Linux/.,Resources,Templates,LICENSE} "$r/bcd-sys/"; sed -i '1s|^#!/usr/bin/bash|#!/bin/bash|' "$r"/bcd-sys/*.sh
  install -m 755 tools/kit/bcd-sys "$r/bin/bcd-sys"
  rm -f "$s/revive-kit/tools.sqfs"; nice mksquashfs "$r" "$s/revive-kit/tools.sqfs" -all-root -no-xattrs -quiet -no-progress -comp zstd -Xcompression-level "${LEVEL:-10}" -processors 3
  echo "$id" > "$k/tools.id"
fi
# Start menu
t=$s/ventoy/theme; cp tools/kit/ventoy.json "$s/ventoy/"; cp tools/kit/theme.txt "$t/"
fig=$(dirname "$(find "$(jq -r '.desktop[]' "$out/base.json" | grep figtree)/" -name Figtree-SemiBold.otf | head -1)")
uv run -q --with cairosvg --with pillow --with numpy python - "$here/revive/desktop/orb.svg" "$k/orb.png" <<'P'
import sys, cairosvg; cairosvg.svg2png(url=sys.argv[1], write_to=sys.argv[2], output_width=300)
P
uv run -q --with numpy --with pillow python tools/art/kit.py "$k/orb.png" "$fig/Figtree-SemiBold.otf" "$t"
"$(j .grub)/bin/grub-mkfont" -s 20 -n "Figtree Medium" -o "$t/figtree20.pf2" "$fig/Figtree-Medium.otf"; "$(j .grub)/bin/grub-mkfont" -s 28 -n "Figtree SemiBold" -o "$t/figtree28.pf2" "$fig/Figtree-SemiBold.otf"
install -m 644 "$(find "$(j .memtest)" -name '*.efi' | head -1)" "$s/revive-kit/zz-memtest.efi"
cp "tools/kit/READ ME.txt" "tools/kit/Claude on Linux.sh" "$s/"; [ -f "$k/claude-on-windows.exe" ] && cp "$k/claude-on-windows.exe" "$s/Claude on Windows.exe"
cp "${TOOL:-target/x86_64-unknown-linux-musl/release/revive}" "$s/revive-kit/revive"; for f in claude-linux claude-windows.exe; do cmp -s "$k/ai/$f" "$s/revive-kit/ai/$f" || cp --reflink=auto "$k/ai/$f" "$s/revive-kit/ai/"; done
cp --reflink=auto "${ISO:-$(ls -t "$out"/reviveos-*[0-9]-x86_64.iso | head -1)}" "$s/ReviveOS.iso"
# OFFLINE="home server": the ISOs that need no internet come along.
rm -f "$s"/ReviveOS*offline*.iso; for e in ${OFFLINE:-}; do cp --reflink=auto "$out"/reviveos-*-"$e"-offline-x86_64.iso "$s/ReviveOS.offline-${e^}.iso"; done
du -ah --max-depth=2 "$s" | sort -rh | head -14
