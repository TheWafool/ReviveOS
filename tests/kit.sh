#!/bin/bash
# kit.sh source|make|start|SUITE: a virtual repair stick. source: the first one, made without Ventoy;
# make: turns it into a real one inside a test PC; start: starts a test PC from that through its menu.
set -e; cd "$(dirname "$0")/.."; d=$HOME/.cache/reviveos/vm/kit; k=$HOME/.cache/reviveos/kit; V=tests/vm.sh; mkdir -p "$d"
case $1 in
source)
  mt=$(jq -r '.rescue.packages[]' ~/.cache/reviveos/out/base.json | grep dosfstools)
  rm -f "$d/source.img"; truncate -s 4G "$d/source.img"; "$mt/bin/mkfs.fat" -F32 -n KIT "$d/source.img" > /dev/null; mcopy -s -i "$d/source.img" "$k/stick/"* ::/; mdir -i "$d/source.img" ::/ | tail -12 ;;
make)
  $V stop kit 2>/dev/null || true; rm -f "$d/stick.img"; truncate -s 6G "$d/stick.img"
  MEM=3072 DRIVE2=$d/source.img DRIVE3=$d/stick.img $V start kit iso
  timeout 170 $V run kit 160 'revive kit list; for x in /dev/sd?; do echo $x $(cat /sys/class/block/${x#/dev/}/size); done; t=$(for x in /dev/sd?; do [ $(cat /sys/class/block/${x#/dev/}/size) = 12582912 ] && echo $x; done); time revive kit make $t'; $V stop kit ;;
start)
  $V stop kit 2>/dev/null || true; sleep 1; MEM=3072 DRIVE3=$d/stick.img BOOT3=0 ${ENVS:-} $V start kit none; sleep "${2:-12}"; $V shot kit "$d/menu.png" ;;
esac
