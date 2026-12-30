# Servers

The Server edition is the same system without a desktop. The difference is what the installer offers and turns on.

## Services

These packages come with a service that is ready for this system:

`openssh`, `docker`, `podman`, `caddy`, `postgresql`, `mariadb`, `valkey`, `samba`, `jellyfin`, `forgejo`,
`tailscale`, `mullvad-vpn`

What was ticked in the installer runs from the first start. A service that is installed later has to be
turned on (`podman` needs no service):

```
pkg install caddy
sudo systemctl enable --now caddy
journalctl -u caddy -e          what it said
```

| Service | Unit | Where its data and settings are |
|---|---|---|
| SSH | `sshd` | `/etc/ssh/sshd_config` |
| Caddy | `caddy` | `/etc/caddy/Caddyfile`, pages in `/srv/www` |
| PostgreSQL | `postgresql` | `/var/lib/postgresql` |
| MariaDB | `mariadb` | `/var/lib/mysql` |
| Valkey | `valkey` | `/var/lib/valkey`; only reachable from this PC |
| Samba | `samba` | `/etc/samba/smb.conf` |
| Jellyfin | `jellyfin` | `/var/lib/jellyfin` |
| Forgejo | `forgejo` | `/var/lib/forgejo` |

## Security

- **There is no firewall yet.** A service that listens on the network can be reached by everyone on it.
- Root cannot log in over SSH. Passwords are allowed at first. Put a key into `~/.ssh/authorized_keys`, then set
  `PasswordAuthentication no` in `/etc/ssh/sshd_config`.

## Your own service

Put a unit into `/etc/systemd/system/NAME.service`. Programs are in `/usr/bin` as usual, which
leads to the running version:

```
[Unit]
Description=My program

[Service]
ExecStart=/usr/bin/python3 /srv/app/main.py
DynamicUser=yes
Restart=on-failure

[Install]
WantedBy=multi-user.target
```

## Keeping it alive

- `pkg update` makes a new version next to the old one. A new kernel or base starts with the next restart, and a
  system that does not come up goes back by itself, also without a screen.
- A service that stops the PC from starting is set aside by the repair; see `/etc/revive/set-aside`.
