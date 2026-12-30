#!/bin/bash
# kit-to-stick.sh /dev/sdX: puts the repair kit on a stick that already has Ventoy. Deletes nothing: other ISOs,
# files and the encrypted login stay. Then reads everything back and compares. Needs tools/kit.sh to have run.
set -euo pipefail; cd "$(dirname "$0")/.."; k=$HOME/.cache/reviveos/kit/stick; dev=${1:?which stick, such as /dev/sdb}; part=${dev}1
[ "$(lsblk -dno TRAN "$dev" | tr -d ' ')" = usb ] || { echo "$dev is not a USB drive"; exit 1; }
[ "$(lsblk -no LABEL "$part")" = Ventoy ] || { echo "$part is not a Ventoy partition"; exit 1; }
[ -s "$k/ReviveOS.iso" ] && [ -s "$k/revive-kit/tools.sqfs" ] || { echo "run tools/kit.sh first"; exit 1; }
at() { lsblk -no MOUNTPOINTS "$part" | head -1; }
close() { cd /; [ -z "$(at)" ] || udisksctl unmount -b "$part" --no-user-interaction > /dev/null; }
trap close EXIT
[ -n "$(at)" ] || udisksctl mount -b "$part" --no-user-interaction > /dev/null; m=$(at)
need=$(du -sm "$k" | cut -f1); free=$(df -m --output=avail "$m" | tail -1 | tr -d ' '); [ "$free" -gt $((need + 200)) ] || { echo "only $free MB free, the kit needs $need MB"; exit 1; }
before=$(ls -A "$m" | sort)
j=$m/ventoy/ventoy.json; if [ -f "$j" ] && ! cmp -s "$j" "$k/ventoy/ventoy.json" && [ ! -f "$j.before-revive" ]; then cp "$j" "$j.before-revive"; fi
rsync -rt --modify-window=2 --info=progress2 --no-inc-recursive "$k/" "$m/"; echo "Writing out..."; sync -f "$m"
gone=$(comm -23 <(echo "$before") <(ls -A "$m" | sort))
close; udisksctl mount -b "$part" -o ro --no-user-interaction > /dev/null; m=$(at)   # opened again, so this reads the stick and not the memory
bad=0; while IFS= read -r f; do cmp -s "$k/$f" "$m/$f" || { echo "DIFFERENT: $f"; bad=1; }; done < <(cd "$k"; find . -type f)
[ -z "$gone" ] || { echo "MISSING NOW: $gone"; bad=1; }
[ $bad = 0 ] && echo "The kit is on the stick, and every file reads back the same."; exit $bad
