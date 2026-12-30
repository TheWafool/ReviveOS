#!/bin/bash
# wifi.sh VM: connects a VM started from the ISO to a simulated router, first with a wrong password.
# Needs the test server from tools/quick.sh and the files from tests/wifi-parts.sh.
cd ~/Projects/ReviveOS; V=$1; shift
timeout 60 tests/vm.sh run $V 55 "cd /; for i in 1 2 3 4 5 6 7 8 9; do ip route | grep -q default && break; sleep 1; done; [ -d /w ] || for f in wifi-test wifi-store; do wget -q -O /run/\$f.tar http://10.0.2.2:8099/\$f.tar; tar xf /run/\$f.tar -C / 2>/dev/null; rm /run/\$f.tar; done; [ -e /sys/class/net/wlan1 ] || sh /w/router.sh $*; ls /sys/class/net; ip -4 -o addr show scope global" | tail -8
timeout 100 tests/vm.sh talk $V '' '\r' '# ' 'revive wifi\r' 'Number' '1\r' 'Password' 'wrong password\r' 'password is wrong' '' 'Number' '1\r' 'Password' 'correct horse\r' 'Connected.' ''
timeout 30 tests/vm.sh run $V 25 'ip -4 -o addr show scope global; revive ai </dev/null 2>&1 | head -4; wpa_cli -p /run/wpa -i wlan1 status | grep -E "ssid=|key_mgmt|pmf|wpa_state"; dmesg | grep -i regulatory | tail -2' | tail -14
