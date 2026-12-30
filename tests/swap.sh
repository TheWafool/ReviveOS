#!/bin/bash
# swap.sh NAME 'EXTRA COMMANDS': from the rescue ISO, puts the newest Revive program into the
# system installed in that test PC, then starts it from its disk. $R is its root folder.
cd "$(dirname "$0")/.."
timeout 45 tests/vm.sh run "$1" 40 "mkdir -p /t /r; mount -o subvol=@nix /dev/nvme0n1p2 /t; mount -o subvol=@ /dev/nvme0n1p2 /r; for v in /t/revive/versions/*; do cp /bin/revive \$v/bin/revive.new && mv \$v/bin/revive.new \$v/bin/revive; done; R=/r; ${2:-true}; umount /t /r; sync" | tail -6
tests/vm.sh stop "$1"; sleep 1; tests/vm.sh start "$1" disk
