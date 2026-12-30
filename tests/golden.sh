#!/bin/bash
# golden.sh: a clean install, started once, that break.sh makes copies of.
set -e; cd "$(dirname "$0")/.."; d=$HOME/.cache/reviveos/vm; tests/vm.sh stop golden 2>/dev/null || true; rm -rf "$d/golden"
tests/vm.sh start golden iso
timeout 200 tests/vm.sh run golden 190 'echo "{\"disk\":\"/dev/nvme0n1\",\"space\":\"whole\",\"hostname\":\"revive\",\"user\":\"sam\",\"password\":\"test1234\",\"server\":\"http://10.0.2.2:8099/server\"}" > /run/a.json; revive setup --answers /run/a.json 2>&1 | tail -2' | tail -4
tests/vm.sh stop golden; sleep 1; tests/vm.sh start golden disk; timeout 60 tests/vm.sh login golden sam test1234
timeout 30 tests/vm.sh run golden 25 'sleep 2; systemctl is-system-running; ls /nix/revive /nix/revive/good-etc | tr "\n" " "; sync; systemd-run -q --on-active=1 systemctl poweroff' | tail -4
for _ in $(seq 20); do systemctl --user -q is-active revive-vm-golden || break; sleep 1; done
