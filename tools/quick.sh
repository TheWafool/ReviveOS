#!/bin/bash
# quick.sh NAME...: builds only the Revive program and swaps it into running test PCs.
set -euo pipefail
cd "$(dirname "$0")/.."; . tools/own.sh; inside "$@"
out=$HOME/.cache/reviveos/out
musl=$(jq -r '.tools[-1]' "$out/base.json")
export CC_x86_64_unknown_linux_musl=$musl/bin/musl-gcc CFLAGS_x86_64_unknown_linux_musl="-U_FORTIFY_SOURCE -D_FORTIFY_SOURCE=0"
cargo build -q --release --target x86_64-unknown-linux-musl -p revive
mkdir -p "$out/tool"; cp target/x86_64-unknown-linux-musl/release/revive "$out/tool/revive"
curl -s -o /dev/null http://127.0.0.1:8099/ || systemd-run --user --quiet --collect --unit revive-test-server python3 -m http.server 8099 --bind 127.0.0.1 --directory "$out"
for vm; do
  timeout 40 tests/vm.sh run "$vm" 35 'for i in 1 2 3 4 5 6 7 8 9; do ip route | grep -q default && break; sleep 1; done; curl -sf -o /bin/r.new http://10.0.2.2:8099/tool/revive || wget -q -O /bin/r.new http://10.0.2.2:8099/tool/revive; chmod 755 /bin/r.new; mv /bin/r.new /bin/revive; sha256sum /bin/revive | cut -c1-12' | tail -4
done
sha256sum "$out/tool/revive" | cut -c1-12
