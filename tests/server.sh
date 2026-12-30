#!/bin/bash
# server.sh: installs a server with every package of the server groups, starts it and checks that each service really answers.
cd "$(dirname "$0")/.."; V=tests/vm.sh; n=srv; d=$HOME/.cache/reviveos/vm/$n; export CACHE=unsafe
p=$(awk -F'|' '/^=/{on=($2 ~ /server/)} on && /^[+-] /{sub(/^[+-] /,"",$1); gsub(/ +$/,"",$1); printf "%s\\\"%s\\\"", (c++?",":""), $1}' revive/src/extras.txt)
if [ "${1:-}" != check ]; then
  $V stop $n 2>/dev/null; rm -rf "$d"; MEM=3072 $V start $n iso
  timeout 580 $V run $n 570 "mkdir -p /etc/revive; echo 'mirror = http://10.0.2.2:8098' >> /etc/revive/revive.conf; echo '{\"disk\":\"/dev/nvme0n1\",\"space\":\"whole\",\"hostname\":\"revive\",\"user\":\"sam\",\"password\":\"test1234\",\"server\":\"http://10.0.2.2:8099/server\",\"extras\":[$(echo "$p" | tr -d '\\')]}' > /run/a.json; time revive setup --answers /run/a.json 2>&1 | tail -4" | tail -9
  $V stop $n; sleep 1; MEM=3072 $V start $n disk
fi
timeout 90 $V login $n sam test1234
timeout 270 $V run $n 260 'export PATH=$PATH:/run/current-system/sw/bin; for i in $(seq 40); do systemctl is-system-running | grep -q starting || break; sleep 2; done; for s in sshd docker caddy postgresql mariadb valkey samba jellyfin forgejo tailscaled; do echo "$s: $(systemctl is-enabled $s) $(systemctl is-active $s)"; done
t() { n=$1; shift; o=$(timeout 75 "$@" 2>&1) && echo "WORKS $n: $(echo "$o" | tail -1 | cut -c1-90)" || echo "FAILS $n: $(echo "$o" | tail -2 | cut -c1-200)"; }
t caddy curl -sf http://127.0.0.1/; t postgresql runuser -u postgres -- psql -Atc "select 1+1"; t mariadb mariadb -Ne "select 1+1"; t valkey valkey-cli ping; t samba bash -c "printf \"pw1\npw1\n\" | smbpasswd -s -a sam && smbclient //127.0.0.1/sam -U sam%pw1 -c ls | tail -1"; t jellyfin curl --retry 20 --retry-delay 3 --retry-all-errors -sf http://127.0.0.1:8096/health; t forgejo curl -sfo /dev/null http://127.0.0.1:3000/; t tailscale bash -c "tailscale status 2>&1 | grep -i logged"; t compose docker compose version; t docker docker run --rm quay.io/podman/hello; t podman podman run --rm quay.io/podman/hello; t podman-user systemd-run -q --pipe --uid=sam -p PAMName=login -E HOME=/home/sam -E PATH=/run/wrappers/bin:$PATH podman run --rm docker.io/library/postgres:alpine id postgres </dev/null
t restic restic version; t borg borg --version; t rclone rclone version; ss -ltnH | tr -s " " | cut -d" " -f4 | sort -u | tr "\n" " "; echo; systemctl list-units --failed --no-legend; free -m | sed -n 2p; df -h / | tail -1' | cut -c1-230
