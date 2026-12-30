#!/bin/bash
# look.sh OUT_DIR: starts the ISO in an invisible VM and photographs the startup and the menu.
cd "$(dirname "$0")/.."; o=$1; mkdir -p "$o"; rm -f "$o"/b*.png; V=tests/vm.sh
$V stop show 2>/dev/null; rm -rf ~/.cache/reviveos/vm/show; $V start show iso
for i in 1 2 3 4 5 6 7 8 9; do sleep 0.7; $V shot show "$o/b$i.png"; done; sleep 5; $V shot show "$o/menu.png"
montage "$o"/b[1-9].png -geometry 330x+4+4 -tile 3x "$o/boot.png"
