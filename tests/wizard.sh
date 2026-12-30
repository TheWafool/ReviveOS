#!/bin/bash
# EDITION=home|server wizard.sh OUT_DIR [VM]: installs ReviveOS through the pages, like a user, with a picture of each.
cd "$(dirname "$0")/.."; o=$1; n=${2:-show}; V=tests/vm.sh; mkdir -p "$o"
k() { $V keys $n "$@"; sleep 0.7; }; p() { $V shot $n "$o/$1.png"; }
k down; k ret; sleep 3; p 0-what; [ "${EDITION:-home}" = server ] && k down; k ret; sleep 1; p 1-disk; k ret; p 2-keyboard; k ret; p 3-zone; k c h i c a g o; p 3-search; k ret; p 4-you
k s a m ret; k t e s t 1 2 3 4 ret; k t e s t 1 2 3 5 ret; p 4-wrong; k backspace 4 ret; k ret; p 5-groups
k down; k right; p 5-open; k left; k down; k down; k right; k down; k spc; for _ in 1 2 3 4 5 6 7 8; do k down; done; k spc; p 5-ticked; k ret; p 6-check
[ "${3:-}" = stop ] && exit; k right; k ret; for i in 1 2 3; do sleep 6; p 7-install$i; done
for _ in $(seq 90); do sleep 3; $V shot $n "$o/7-last.png"; $V log $n 3 | grep -q 'revive login' && break; done; p 8-end
