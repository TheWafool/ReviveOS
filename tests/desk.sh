#!/bin/bash
# desk.sh VM: waits for a test PC's login screen, logs in as sam and waits until the desktop is there.
cd "$(dirname "$0")/.."; V=tests/vm.sh; timeout 60 $V login "$1" sam test1234 > /dev/null 2>&1
up() { timeout 45 $V run "$1" 40 "for i in \$(seq 35); do pgrep -f 'quickshell.*$2' > /dev/null && break; sleep 1; done; sleep 4; pgrep -f 'quickshell.*$2' > /dev/null && echo yes" | grep -q '^yes'; }
timeout 8 $V run "$1" 6 "pgrep -u sam -f 'quickshell.*shell.qml' > /dev/null && echo yes" | grep -q '^yes' && { echo "already in"; exit; }
up "$1" login.qml || { echo "no login screen"; exit 1; }
$V keys "$1" t e s t 1 2 3 4 ret; up "$1" shell.qml && echo "logged in" || { echo "no desktop"; exit 1; }
