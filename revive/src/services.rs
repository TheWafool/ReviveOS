//! Background services for packages that need one. Nixpkgs leaves these to NixOS, so without
//! this file `pkg install docker` would bring a Docker that nothing starts.
//!
//! Each is only there while its package is installed. The installer turns on what was ticked;
//! later it is `sudo systemctl enable --now NAME`. Databases listen on this PC only.

use crate::version::App;
use anyhow::Result;
use std::fs;
use std::path::Path;

struct Service {
    package: &'static str,
    /// None: only users, folders and settings.
    unit: Option<&'static str>,
    about: &'static str,
    /// The `[Service]` lines. `{sw}` is where the programs are.
    run: &'static str,
    users: &'static str,
    /// Folders and first settings, as tmpfiles lines. Files that exist are left alone.
    files: &'static str,
}

const SERVICES: &[Service] = &[
    Service {
        package: "openssh",
        // Its file is in etc.rs, because it exists on every system.
        unit: Some("sshd"),
        about: "",
        run: "",
        users: "",
        files: "",
    },
    Service {
        package: "docker",
        unit: Some("docker"),
        about: "Docker containers",
        run: "Type=notify\nEnvironment=PATH={sw}/bin\nExecStartPre=-{sw}/bin/modprobe -a overlay br_netfilter veth\nExecStart={sw}/bin/dockerd\nExecReload={sw}/bin/kill -HUP $MAINPID\nKillMode=process\nDelegate=yes\nTasksMax=infinity\nLimitNOFILE=1048576\nTimeoutStartSec=120\n",
        users: "g docker - -\n",
        files: "",
    },
    Service {
        package: "podman",
        unit: None,
        about: "",
        run: "",
        users: "",
        files: "d /etc/containers 0755 root root -\nf /etc/containers/policy.json 0644 root root - {\"default\":[{\"type\":\"insecureAcceptAnything\"}]}\nf /etc/containers/registries.conf 0644 root root - unqualified-search-registries = [\"docker.io\", \"quay.io\"]\\n\n",
    },
    Service {
        package: "caddy",
        unit: Some("caddy"),
        about: "Caddy web server",
        run: "Type=notify\nUser=caddy\nGroup=caddy\nEnvironment=XDG_DATA_HOME=/var/lib XDG_CONFIG_HOME=/var/lib/caddy HOME=/var/lib/caddy\nExecStart={sw}/bin/caddy run --environ --config /etc/caddy/Caddyfile\nExecReload={sw}/bin/caddy reload --config /etc/caddy/Caddyfile --force\nStateDirectory=caddy\nAmbientCapabilities=CAP_NET_BIND_SERVICE\nProtectSystem=full\nPrivateTmp=true\nLimitNOFILE=1048576\n",
        users: "u caddy - \"Web server\" /var/lib/caddy\n",
        files: "d /etc/caddy 0755 root root -\nd /srv/www 0755 root root -\nf /etc/caddy/Caddyfile 0644 root root - # Your web pages go into /srv/www. For HTTPS, replace :80 with your domain.\\n:80 {\\n\\troot * /srv/www\\n\\tfile_server\\n}\\n\nf /srv/www/index.html 0644 root root - <h1>This server works.</h1><p>Put your pages into /srv/www.</p>\\n\n",
    },
    Service {
        // Finds its modules only from its real folder, not through the link in `sw`.
        package: "postgresql",
        unit: Some("postgresql"),
        about: "PostgreSQL database",
        run: "Type=notify\nUser=postgres\nGroup=postgres\nStateDirectory=postgresql\nStateDirectoryMode=0700\nRuntimeDirectory=postgresql\nExecStartPre={sw}/bin/bash -c 'test -e /var/lib/postgresql/data/PG_VERSION || $(readlink -f {sw}/bin/initdb) -D /var/lib/postgresql/data --auth-local=peer --auth-host=scram-sha-256 -E UTF8 --locale=C.UTF-8'\nExecStart={sw}/bin/bash -c 'exec $(readlink -f {sw}/bin/postgres) -D /var/lib/postgresql/data -k /run/postgresql'\nKillSignal=SIGINT\nKillMode=mixed\nTimeoutSec=120\nOOMScoreAdjust=-500\n",
        users: "u postgres - \"PostgreSQL\" /var/lib/postgresql /run/current-system/sw/bin/bash\n",
        files: "",
    },
    Service {
        package: "mariadb",
        unit: Some("mariadb"),
        about: "MariaDB database",
        run: "Type=notify\nUser=mysql\nGroup=mysql\nStateDirectory=mysql\nStateDirectoryMode=0700\nRuntimeDirectory=mysqld\nExecStartPre={sw}/bin/bash -c 'p=$(readlink -f {sw}/bin/mariadbd); test -d /var/lib/mysql/mysql || {sw}/bin/mariadb-install-db --no-defaults --datadir=/var/lib/mysql --basedir=$${p%%/bin/*} --auth-root-authentication-method=socket --auth-root-socket-user=root --skip-test-db'\nExecStart={sw}/bin/mariadbd --no-defaults --datadir=/var/lib/mysql --socket=/run/mysqld/mysqld.sock --bind-address=127.0.0.1\nTimeoutSec=120\nOOMScoreAdjust=-500\n",
        users: "u mysql - \"MariaDB\" /var/lib/mysql\n",
        files: "",
    },
    Service {
        package: "valkey",
        unit: Some("valkey"),
        about: "Valkey, a Redis-compatible store",
        run: "User=valkey\nGroup=valkey\nStateDirectory=valkey\nStateDirectoryMode=0700\nExecStart={sw}/bin/valkey-server --bind 127.0.0.1 --port 6379 --dir /var/lib/valkey\nNoNewPrivileges=true\nPrivateTmp=true\n",
        users: "u valkey - \"Valkey\" /var/lib/valkey\n",
        files: "",
    },
    Service {
        package: "samba",
        unit: Some("samba"),
        about: "Shared folders for Windows, Mac and Linux",
        run: "Type=notify\nStateDirectory=samba\nCacheDirectory=samba\nLogsDirectory=samba\nRuntimeDirectory=samba\nExecStart={sw}/bin/smbd --foreground --no-process-group --configfile=/etc/samba/smb.conf\nExecReload={sw}/bin/kill -HUP $MAINPID\n",
        users: "",
        files: "d /etc/samba 0755 root root -\nd /var/lib/samba/private 0700 root root -\nf /etc/samba/smb.conf 0644 root root - # Give each person a password first: sudo smbpasswd -a NAME\\n[global]\\nserver role = standalone server\\nmap to guest = never\\nserver min protocol = SMB2\\nload printers = no\\n\\n[homes]\\ncomment = Home folder\\nbrowseable = no\\nread only = no\\n\n",
    },
    Service {
        package: "jellyfin",
        unit: Some("jellyfin"),
        about: "Jellyfin media server",
        run: "User=jellyfin\nGroup=jellyfin\nStateDirectory=jellyfin\nCacheDirectory=jellyfin\nLogsDirectory=jellyfin\nWorkingDirectory=/var/lib/jellyfin\nExecStart={sw}/bin/jellyfin --datadir /var/lib/jellyfin --configdir /var/lib/jellyfin/config --cachedir /var/cache/jellyfin --logdir /var/log/jellyfin\nSuccessExitStatus=0 143\nTimeoutSec=30\nPrivateTmp=true\nNoNewPrivileges=true\n",
        users: "u jellyfin - \"Jellyfin\" /var/lib/jellyfin\nm jellyfin video\nm jellyfin render\n",
        files: "",
    },
    Service {
        package: "forgejo",
        unit: Some("forgejo"),
        about: "Forgejo, your own Git server",
        run: "User=forgejo\nGroup=forgejo\nStateDirectory=forgejo\nWorkingDirectory=/var/lib/forgejo\nEnvironment=USER=forgejo HOME=/var/lib/forgejo FORGEJO_WORK_DIR=/var/lib/forgejo GITEA_WORK_DIR=/var/lib/forgejo PATH={sw}/bin\nExecStart={sw}/bin/forgejo web --port 3000 --config /var/lib/forgejo/app.ini\nNoNewPrivileges=true\nPrivateTmp=true\n",
        users: "u forgejo - \"Git server\" /var/lib/forgejo /run/current-system/sw/bin/bash\n",
        files: "",
    },
    Service {
        package: "tailscale",
        unit: Some("tailscaled"),
        about: "Tailscale, a private network between your devices",
        run: "Type=notify\nEnvironment=PATH={sw}/bin\nExecStartPre=-{sw}/bin/modprobe tun\nExecStart={sw}/bin/tailscaled --state=/var/lib/tailscale/tailscaled.state --socket=/run/tailscale/tailscaled.sock\nExecStopPost={sw}/bin/tailscaled --cleanup\nStateDirectory=tailscale\nStateDirectoryMode=0700\nRuntimeDirectory=tailscale\n",
        users: "",
        files: "",
    },
    Service {
        package: "mullvad-vpn",
        unit: Some("mullvad-daemon"),
        about: "Mullvad VPN",
        run: "Environment=PATH={sw}/bin\nExecStartPre=-{sw}/bin/modprobe -a tun wireguard\nExecStart={sw}/bin/mullvad-daemon -v --disable-stdout-timestamps\n",
        users: "",
        files: "",
    },
];

fn of(package: &str) -> Option<&'static Service> {
    SERVICES.iter().find(|s| s.package == package)
}

/// The service that belongs to a package, without `.service`.
pub fn unit(package: &str) -> Option<&'static str> {
    of(package)?.unit
}

fn text(s: &Service) -> String {
    format!(
        "[Unit]\nDescription={}\nAfter=network.target\nStartLimitIntervalSec=120\nStartLimitBurst=4\n\n[Service]\n{}Restart=on-failure\nRestartSec=3\n\n[Install]\nWantedBy=multi-user.target\n",
        s.about,
        s.run.replace("{sw}", "/run/current-system/sw")
    )
}

pub fn add(run: &Path, apps: &[App]) -> Result<()> {
    let put = |dir: &str, name: String, text: &str| -> Result<()> {
        if text.is_empty() {
            return Ok(());
        }
        let path = run.join(dir).join(name);
        crate::store::remove(&path)?;
        fs::create_dir_all(run.join(dir))?;
        Ok(fs::write(path, text)?)
    };
    for s in apps.iter().filter_map(|a| of(&a.name)) {
        if let Some(unit) = s.unit.filter(|_| !s.run.is_empty()) {
            put("systemd/system", format!("{unit}.service"), &text(s))?;
        }
        let conf = format!("revive-{}.conf", s.package);
        put("sysusers.d", conf.clone(), s.users)?;
        put("tmpfiles.d", conf, s.files)?;
    }
    Ok(())
}

/// Turns on the services of the ticked packages in a system that is being installed.
pub fn enable(root: &Path, apps: &[App]) -> Result<()> {
    let on = root.join("etc/systemd/system/multi-user.target.wants");
    for unit in apps.iter().filter_map(|a| unit(&a.name)) {
        fs::create_dir_all(&on)?;
        let link = on.join(format!("{unit}.service"));
        crate::store::remove(&link)?;
        std::os::unix::fs::symlink(format!("/run/systemd/system/{unit}.service"), link)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_for_installed_packages() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("revive-services-{}", std::process::id()));
        let app = |n: &str| App {
            name: n.into(),
            version: String::new(),
            paths: Vec::new(),
        };
        add(&dir, &[app("docker"), app("firefox"), app("openssh")])?;
        let units = dir.join("systemd/system");
        let docker = fs::read_to_string(units.join("docker.service"))?;
        assert!(docker.contains("ExecStart=/run/current-system/sw/bin/dockerd\n"));
        assert_eq!(fs::read_dir(&units)?.count(), 1, "sshd's is in etc.rs");
        enable(&dir, &[app("docker"), app("firefox"), app("openssh")])?;
        let on = dir.join("etc/systemd/system/multi-user.target.wants");
        assert_eq!(fs::read_dir(on)?.count(), 2);
        for s in SERVICES {
            assert!(!text(s).contains("{sw}"), "{}", s.package);
            assert!(s.files.is_empty() || s.files.ends_with('\n'));
        }
        fs::remove_dir_all(dir)?;
        Ok(())
    }
}
