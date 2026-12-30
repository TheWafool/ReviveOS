#!/bin/bash
# update.sh VM ['MORE COMMANDS']: builds the program and catalog, updates a running test PC from them and restarts it.
set -e; cd "$(dirname "$0")/.."; cargo fmt; cargo clippy --all-targets -q -- -D warnings
CATALOG_ONLY=1 FAST=1 tools/build.sh > /dev/null 2>&1; tests/vm.sh login "$1" sam test1234 > /dev/null || true
timeout 300 tests/vm.sh run "$1" 290 "${2:-true}; pkg update -y 2>&1 | tail -2; sync; systemd-run -q --on-active=1 systemctl reboot" | cut -c1-150
