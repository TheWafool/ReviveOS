#!/bin/bash
# Packs a fake router for the Wi-Fi tests: a simulated Wi-Fi card, hostapd and iw.
set -euo pipefail
out=$HOME/.cache/reviveos/out; t=$(mktemp -d); export PATH=$HOME/.nix-profile/bin:$PATH
mapfile -t p < <(jq -r '.wifiTest[]' "$out/base.json")
nix-store -r "${p[@]}" --add-root "$out/roots/wifi" > /dev/null 2>&1
for k in base rescue; do
  m=$(jq -r ".$k.modules" "$out/base.json"); r=$(ls "$m/lib/modules"); mkdir -p "$t/w/ko/$r"
  for n in mac80211_hwsim bridge stp llc; do xz -dc "$(find "$m/lib/modules/$r/kernel" -name "$n.ko.xz")" > "$t/w/ko/$r/$n.ko"; done
done
cat > "$t/w/router.sh" <<R
#!/bin/sh
# Turns one simulated card plus the wired port into a router called Home Wi-Fi.
export PATH=${p[0]}/bin:${p[1]}/bin:${p[2]}/bin:\$PATH
kind=\${1:-WPA-PSK}; protect=\${2:-1}
modprobe mac80211 2>/dev/null
for m in llc stp bridge "mac80211_hwsim radios=2"; do set -- \$m; insmod /w/ko/\$(uname -r)/\$1.ko \$2; done
sleep 1
wired=\$(ls /sys/class/net | grep -E '^(eth|en)' | head -1)
ip netns add router; phy=\$(cat /sys/class/net/wlan0/phy80211/name)
iw phy \$phy set netns name router; ip link set \$wired netns router
in="ip netns exec router"
\$in ip link add br0 type bridge; \$in ip link set br0 up; \$in ip link set \$wired up; \$in ip link set \$wired master br0
printf 'interface=wlan0\nbridge=br0\nssid=Home Wi-Fi\nhw_mode=g\nchannel=1\nwpa=2\nwpa_key_mgmt=%s\nrsn_pairwise=CCMP\nieee80211w=%s\nwpa_passphrase=correct horse\n' "\$kind" "\$protect" > /tmp/ap.conf
\$in hostapd -B /tmp/ap.conf | tail -1
R
tar -C "$t" -cf "$out/wifi-test.tar" w; nix-store -qR "${p[@]}" | sort -u | tar -cf "$out/wifi-store.tar" -T - 2>/dev/null; rm -r "$t"; ls -la "$out"/wifi-*.tar | awk '{print $5,$9}'
