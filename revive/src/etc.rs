//! Default files in /etc and our own services.
//!
//! /etc belongs to the user. A file we ship is only replaced by a newer one while
//! nobody has edited it; otherwise ours is saved next to it as `name.new`.

use crate::store::write_atomic;
use anyhow::Result;
use ring::digest;
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;

const SW: &str = "/run/current-system/sw";

enum Kind {
    File(u32, String),
    Link(&'static str),
}

fn pam(session: bool, extra: &str) -> Kind {
    let mut s = String::from(extra);
    s += "auth required pam_unix.so try_first_pass nullok\n\
          account required pam_unix.so\n\
          password required pam_unix.so nullok yescrypt\n\
          session required pam_unix.so\n";
    if session {
        s += "session required pam_limits.so\n\
              session required pam_loginuid.so\n\
              session optional /run/current-system/systemd/lib/security/pam_systemd.so\n";
    }
    Kind::File(0o644, s)
}

/// For the login screen: the password also opens the store where apps keep theirs.
fn pam_with_keyring() -> Kind {
    let Kind::File(mode, mut s) = pam(true, "auth requisite pam_nologin.so\n") else {
        unreachable!("pam() always makes a file")
    };
    for (kind, more) in [
        ("auth", ""),
        ("password", " use_authtok"),
        ("session", " auto_start"),
    ] {
        // The minus: no complaint on PCs without a desktop.
        s += &format!("-{kind} optional {SW}/lib/security/pam_gnome_keyring.so{more}\n");
    }
    Kind::File(mode, s)
}

fn files() -> Vec<(&'static str, Kind)> {
    let own = crate::desktop::data_dirs();
    let text = |s: &str| Kind::File(0o644, s.to_owned());
    let version = env!("CARGO_PKG_VERSION");
    vec![
        (
            "os-release",
            Kind::File(
                0o644,
                format!(
                    "NAME=ReviveOS\nID=revive\nVERSION_ID={version}\nPRETTY_NAME=\"ReviveOS {version}\"\nANSI_COLOR=\"1;36\"\n"
                ),
            ),
        ),
        (
            "issue",
            Kind::File(0o644, format!("\nReviveOS {version}\n\n")),
        ),
        ("hosts", text("127.0.0.1 localhost\n::1 localhost\n")),
        (
            "nsswitch.conf",
            text(
                "passwd: files\ngroup: files\nshadow: files\nhosts: files dns\nnetworks: files\nservices: files\nprotocols: files\n",
            ),
        ),
        (
            "shells",
            Kind::File(
                0o644,
                format!("/bin/sh\n/bin/bash\n{SW}/bin/bash\n{SW}/bin/fish\n"),
            ),
        ),
        (
            "login.defs",
            text(
                "ENCRYPT_METHOD YESCRYPT\nUID_MIN 1000\nUID_MAX 60000\nGID_MIN 1000\nGID_MAX 60000\nSYS_UID_MIN 400\nSYS_UID_MAX 999\nSYS_GID_MIN 400\nSYS_GID_MAX 999\nUMASK 077\nHOME_MODE 0700\nUSERGROUPS_ENAB yes\nCREATE_HOME yes\nDEFAULT_HOME yes\nTTYGROUP tty\nTTYPERM 0620\n",
            ),
        ),
        (
            "profile",
            Kind::File(
                0o644,
                format!(
                    "# System-wide settings for login shells. Your own go in ~/.profile.\n\
                     export PATH=\"$HOME/.local/bin:/run/wrappers/bin:{SW}/bin\"\n\
                     export XDG_DATA_DIRS=\"{own}:$HOME/.local/share:$HOME/.local/share/flatpak/exports/share:/usr/local/share:{SW}/share\"\n\
                     export XDG_CONFIG_DIRS=\"/etc/xdg:{SW}/etc/xdg\"\n\
                     export TERMINFO_DIRS=\"{SW}/share/terminfo\"\n\
                     export SSL_CERT_FILE=/etc/ssl/certs/ca-certificates.crt\n\
                     export NIX_SSL_CERT_FILE=/etc/ssl/certs/ca-certificates.crt\n\
                     export LANG=\"${{LANG:-C.UTF-8}}\" EDITOR=\"${{EDITOR:-nano}}\" PAGER=\"${{PAGER:-less}}\" LESS=\"${{LESS:--R}}\"\n\
                     umask 022\n\
                     for f in /etc/profile.d/*.sh; do [ -r \"$f\" ] && . \"$f\"; done; unset f\n\
                     [ -n \"$BASH_VERSION\" ] && [ -r /etc/bashrc ] && . /etc/bashrc\n"
                ),
            ),
        ),
        (
            "bashrc",
            text(
                "# System-wide settings for interactive Bash. Your own go in ~/.bashrc.\ncase $- in *i*) ;; *) return ;; esac\nPS1='\\[\\e[1;36m\\]\\u@\\h\\[\\e[0m\\] \\w \\$ '\nHISTSIZE=10000 HISTFILESIZE=20000 HISTCONTROL=ignoreboth:erasedups\nshopt -s histappend checkwinsize\nalias ls='ls --color=auto' ll='ls -lh' grep='grep --color=auto'\n",
            ),
        ),
        ("fish/config.fish", text(include_str!("config.fish"))),
        (
            "inputrc",
            text(
                "set bell-style none\nset completion-ignore-case on\n\"\\e[A\": history-search-backward\n\"\\e[B\": history-search-forward\n\"\\e[3~\": delete-char\n\"\\e[H\": beginning-of-line\n\"\\e[F\": end-of-line\n",
            ),
        ),
        (
            "sudoers",
            Kind::File(
                0o440,
                format!(
                    "Defaults secure_path=\"/run/wrappers/bin:{SW}/bin\"\nDefaults env_keep += \"TERMINFO_DIRS SSL_CERT_FILE NIX_SSL_CERT_FILE EDITOR\"\nDefaults lecture=never\nroot ALL=(ALL:ALL) ALL\n%wheel ALL=(ALL:ALL) ALL\n@includedir /etc/sudoers.d\n"
                ),
            ),
        ),
        ("pam.d/login", pam(true, "auth requisite pam_nologin.so\n")),
        ("pam.d/systemd-user", pam(true, "")),
        ("pam.d/greetd", pam_with_keyring()),
        ("pam.d/sshd", pam(true, "auth requisite pam_nologin.so\n")),
        (
            "ssh/sshd_config",
            text(
                "# Remote login. Off unless this is a server: sudo systemctl enable --now sshd\nPermitRootLogin no\nUsePAM yes\nMaxAuthTries 4\nLoginGraceTime 30\nPrintMotd no\nAcceptEnv LANG LC_*\nSubsystem sftp internal-sftp\n# With a key in ~/.ssh/authorized_keys, \"no\" here is safer.\nPasswordAuthentication yes\n",
            ),
        ),
        ("pam.d/polkit-1", pam(false, "")),
        ("pam.d/revive-lock", pam(false, "")),
        (
            "polkit-1/rules.d/10-revive.rules",
            text(
                "// Whoever may use sudo may also approve changes in windows.\npolkit.addAdminRule(function(action, subject) { return [\"unix-group:wheel\"]; });\n\n// Whoever sits at this PC may connect it to a network, without a second password.\npolkit.addRule(function(action, subject) {\n  if (action.id == \"org.freedesktop.NetworkManager.settings.modify.system\" && subject.local && subject.active)\n    return polkit.Result.YES;\n});\n",
            ),
        ),
        (
            "xdg/xdg-desktop-portal/revive-portals.conf",
            text(
                "[preferred]\ndefault=gtk\norg.freedesktop.impl.portal.ScreenCast=wlr\norg.freedesktop.impl.portal.Screenshot=wlr\n",
            ),
        ),
        (
            "UPower/UPower.conf",
            text(
                "[UPower]\nPercentageLow=20\nPercentageCritical=5\nPercentageAction=2\nCriticalPowerAction=PowerOff\n",
            ),
        ),
        (
            "fonts/fonts.conf",
            text(include_str!("../desktop/fonts.conf")),
        ),
        // Apps follow the desktop's dark look. GTK 4 and KDE apps ask the portal (`desktop.rs`).
        (
            "xdg/gtk-3.0/settings.ini",
            text(
                "[Settings]\ngtk-application-prefer-dark-theme=1\ngtk-font-name=Figtree Medium 10.5\n",
            ),
        ),
        // What opens what, until the user chooses something else.
        (
            "xdg/mimeapps.list",
            text("[Default Applications]\ninode/directory=revive-files.desktop\n"),
        ),
        (
            "xdg/foot/foot.ini",
            text(include_str!("../desktop/foot.ini")),
        ),
        ("pam.d/sudo", pam(false, "")),
        ("pam.d/su", pam(false, "auth sufficient pam_rootok.so\n")),
        ("pam.d/passwd", pam(false, "")),
        (
            "pam.d/chpasswd",
            pam(false, "auth sufficient pam_rootok.so\n"),
        ),
        (
            "pam.d/runuser",
            pam(false, "auth sufficient pam_rootok.so\n"),
        ),
        (
            "pam.d/other",
            text(
                "auth required pam_deny.so\naccount required pam_deny.so\npassword required pam_deny.so\nsession required pam_deny.so\n",
            ),
        ),
        (
            "systemd/system.conf.d/10-revive.conf",
            Kind::File(
                0o644,
                format!(
                    "[Manager]\nDefaultEnvironment=\"PATH=/run/wrappers/bin:{SW}/bin\"\nManagerEnvironment=\"PATH=/run/wrappers/bin:{SW}/bin\"\nDefaultTimeoutStopSec=20s\n"
                ),
            ),
        ),
        (
            "systemd/user.conf.d/10-revive.conf",
            Kind::File(
                0o644,
                format!(
                    "[Manager]\nManagerEnvironment=\"PATH=/run/wrappers/bin:{SW}/bin\"\nDefaultTimeoutStopSec=20s\n"
                ),
            ),
        ),
        (
            "systemd/journald.conf.d/10-revive.conf",
            text("[Journal]\nSystemMaxUse=200M\n"),
        ),
        (
            "systemd/timesyncd.conf.d/10-revive.conf",
            text("[Time]\nFallbackNTP=0.pool.ntp.org 1.pool.ntp.org 2.pool.ntp.org\n"),
        ),
        ("dbus-1/system.conf", text(include_str!("dbus-system.conf"))),
        (
            "dbus-1/session.conf",
            text(include_str!("dbus-session.conf")),
        ),
        (
            "NetworkManager/NetworkManager.conf",
            text(
                "[main]\nplugins=keyfile\ndhcp=internal\nrc-manager=file\n\n[logging]\nlevel=WARN\n",
            ),
        ),
        (
            "revive/revive.conf",
            text(
                "# ReviveOS settings.\n\n# Where `pkg update` looks for new catalogs. Empty: updates are off.\nserver =\n\n# A closer copy of cache.nixos.org to download packages from. Empty: none.\nmirror =\n",
            ),
        ),
        (
            "ssl/certs/ca-certificates.crt",
            Kind::Link("/run/current-system/cacert/etc/ssl/certs/ca-bundle.crt"),
        ),
        (
            "ssl/certs/ca-bundle.crt",
            Kind::Link("/run/current-system/cacert/etc/ssl/certs/ca-bundle.crt"),
        ),
        (
            "zoneinfo",
            Kind::Link("/run/current-system/tzdata/share/zoneinfo"),
        ),
        ("mtab", Kind::Link("/proc/mounts")),
    ]
}

fn sum(data: &[u8]) -> String {
    let d = digest::digest(&digest::SHA256, data);
    d.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// Brings /etc up to date without touching anything the user changed.
/// Returns the files where the user's version was kept.
pub fn sync(root: &Path) -> Result<Vec<String>> {
    let state_file = root.join("var/lib/revive/etc.json");
    let mut state: BTreeMap<String, String> = fs::read(&state_file)
        .ok()
        .and_then(|t| serde_json::from_slice(&t).ok())
        .unwrap_or_default();
    let mut kept = Vec::new();
    for (name, kind) in files() {
        let path = root.join("etc").join(name);
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        match kind {
            Kind::Link(target) => {
                if fs::symlink_metadata(&path).is_err() {
                    symlink(target, &path)?;
                }
            }
            Kind::File(mode, text) => {
                let new = sum(text.as_bytes());
                let have = fs::read(&path).ok().map(|d| sum(&d));
                let edited = match (&have, state.get(name)) {
                    (None, _) => false,
                    (Some(h), _) if *h == new => {
                        state.insert(name.to_owned(), new);
                        continue;
                    }
                    (Some(h), Some(shipped)) => h != shipped,
                    (Some(_), None) => true,
                };
                let to = if edited {
                    kept.push(name.to_owned());
                    // Offer a default only when it is really new, and only once.
                    let known = [name.to_owned(), format!("{name}.new")];
                    if known.iter().any(|k| state.get(k) == Some(&new)) {
                        continue;
                    }
                    state.insert(format!("{name}.new"), new);
                    root.join("etc").join(format!("{name}.new"))
                } else {
                    state.insert(name.to_owned(), new);
                    path
                };
                write_atomic(&to, text.as_bytes())?;
                fs::set_permissions(&to, fs::Permissions::from_mode(mode))?;
            }
        }
    }
    fs::create_dir_all(root.join("etc/sudoers.d"))?;
    fs::set_permissions(
        root.join("etc/sudoers.d"),
        fs::Permissions::from_mode(0o750),
    )?;
    write_atomic(&state_file, &serde_json::to_vec_pretty(&state)?)?;
    Ok(kept)
}

/// Whether we ship a default for this file.
pub fn ships(name: &str) -> bool {
    files().iter().any(|(n, _)| *n == name)
}

/// Adds our services and settings to the units gathered from packages.
pub fn add_units(run: &Path) -> Result<()> {
    let units = run.join("systemd/system");
    let write = |name: &str, text: &str| -> Result<()> {
        let path = units.join(name);
        crate::store::remove(&path)?;
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        Ok(fs::write(path, text)?)
    };
    let login = |args: &str| {
        format!(
            "[Service]\nExecStartPre=-/run/current-system/bin/revive splash-stop\nExecStart=\nExecStart=-{SW}/bin/agetty --login-program {SW}/bin/login {args}\n"
        )
    };
    write(
        "getty@.service.d/revive.conf",
        &login("--noreset --noclear - ${TERM}"),
    )?;
    write(
        "serial-getty@.service.d/revive.conf",
        &login("--noreset --noclear --keep-baud 115200,57600,38400,9600 - ${TERM}"),
    )?;
    write(
        "console-getty.service.d/revive.conf",
        &login("--noreset --noclear --keep-baud 115200,57600,38400,9600 - ${TERM}"),
    )?;
    // Tells the boot menu this start worked, so it stops counting attempts.
    write(
        "revive-boot-ok.service",
        "[Unit]\nDescription=Check that this start worked\nAfter=dbus.service systemd-logind.service NetworkManager.service\nWants=dbus.service systemd-logind.service\nBefore=boot-complete.target\n\n[Service]\nType=oneshot\nRemainAfterExit=yes\nExecStart=/run/current-system/bin/revive boot-ok\n",
    )?;
    write(
        "revive-guard.service",
        "[Unit]\nDescription=Keep the PC usable when memory runs out\n\n[Service]\nExecStart=/run/current-system/bin/revive guard\nRestart=always\nRestartSec=1\nOOMScoreAdjust=-1000\nMemoryMin=32M\nCPUWeight=1000\nIOWeight=1000\n",
    )?;
    // A new system that ends in emergency mode, or is not up after 5 minutes, goes back too.
    write(
        "emergency.service.d/revive.conf",
        "[Service]\nExecStartPre=-/run/current-system/bin/revive trial-failed emergency\n",
    )?;
    write(
        "revive-trial.service",
        "[Unit]\nDescription=Go back if a new system does not work\n\n[Service]\nType=oneshot\nExecStart=/run/current-system/bin/revive trial-failed\n",
    )?;
    write(
        "revive-trial.timer",
        "[Unit]\nDescription=Time limit for the first start of a new system\nDefaultDependencies=no\n\n[Timer]\nOnBootSec=5min\nAccuracySec=5s\n",
    )?;
    write(
        "NetworkManager.service.d/revive.conf",
        "[Unit]\nWants=dbus.service\n",
    )?;
    // These would ask questions at first start or need parts we do not ship.
    for off in [
        "systemd-firstboot.service",
        "systemd-sysinstall.service",
        "systemd-repart.service",
        "systemd-hwdb-update.service",
        "systemd-update-done.service",
        "systemd-journal-catalog-update.service",
    ] {
        for w in [
            "sysinit.target.wants",
            "system-install.target.wants",
            "initrd-root-fs.target.wants",
        ] {
            crate::store::remove(&units.join(w).join(off))?;
        }
    }
    let want = |target: &str, unit: &str, of: &str| -> Result<()> {
        let link = units.join(target).join(unit);
        if fs::symlink_metadata(&link).is_ok() {
            return Ok(());
        }
        if let Some(dir) = link.parent() {
            fs::create_dir_all(dir)?;
        }
        Ok(symlink(format!("/run/systemd/system/{of}"), link)?)
    };
    want(
        "multi-user.target.wants",
        "revive-boot-ok.service",
        "revive-boot-ok.service",
    )?;
    want(
        "multi-user.target.wants",
        "revive-guard.service",
        "revive-guard.service",
    )?;
    want(
        "sysinit.target.wants",
        "revive-trial.timer",
        "revive-trial.timer",
    )?;
    want("getty.target.wants", "getty@tty1.service", "getty@.service")?;
    want("sockets.target.wants", "dbus.socket", "dbus.socket")?;
    want(
        "multi-user.target.wants",
        "NetworkManager.service",
        "NetworkManager.service",
    )?;
    want(
        "multi-user.target.wants",
        "remote-fs.target",
        "remote-fs.target",
    )?;
    want(
        "sysinit.target.wants",
        "systemd-timesyncd.service",
        "systemd-timesyncd.service",
    )?;
    want(
        "boot-complete.target.requires",
        "revive-boot-ok.service",
        "revive-boot-ok.service",
    )?;
    for (alias, unit) in [
        ("default.target", "multi-user.target"),
        ("autovt@.service", "getty@.service"),
        (
            "dbus-org.freedesktop.nm-dispatcher.service",
            "NetworkManager-dispatcher.service",
        ),
        (
            "dbus-org.freedesktop.login1.service",
            "systemd-logind.service",
        ),
        (
            "dbus-org.freedesktop.timesync1.service",
            "systemd-timesyncd.service",
        ),
    ] {
        let link = units.join(alias);
        crate::store::remove(&link)?;
        symlink(unit, link)?;
    }
    // A drive that is not there should not hold up the start or the shutdown for long.
    // Only runs where it was turned on, as the installer does for a server.
    fs::write(
        run.join("systemd/system/sshd.service"),
        "[Unit]\nDescription=Remote login (SSH)\nAfter=network.target\nConditionPathExists=/run/current-system/sw/bin/sshd\n\n[Service]\nExecStartPre=/run/current-system/sw/bin/mkdir -p -m 755 /var/empty\nExecStartPre=/run/current-system/sw/bin/ssh-keygen -A\nExecStart=/run/current-system/sw/bin/sshd -D -e -f /etc/ssh/sshd_config\nExecReload=/run/current-system/sw/bin/kill -HUP $MAINPID\nKillMode=process\nRestart=on-failure\nOOMScoreAdjust=-900\n\n[Install]\nWantedBy=multi-user.target\n",
    )?;
    let conf = run.join("systemd/system.conf.d");
    fs::create_dir_all(&conf)?;
    fs::write(
        conf.join("revive.conf"),
        "[Manager]\nDefaultDeviceTimeoutSec=25s\nDefaultTimeoutStopSec=30s\n",
    )?;
    let users = run.join("sysusers.d");
    fs::create_dir_all(&users)?;
    fs::write(
        users.join("revive.conf"),
        "g networkmanager - -\ng wpa_supplicant - -\ng systemd-journal - -\nu sshd - \"Remote login\" /var/empty\n",
    )?;
    let tmp = run.join("tmpfiles.d");
    fs::create_dir_all(&tmp)?;
    // These fill /etc with files that Revive or NetworkManager look after.
    for f in [
        "etc.conf",
        "systemd-resolve.conf",
        "provision.conf",
        "20-systemd-ssh-generator.conf",
        "20-systemd-shell-extra.conf",
    ] {
        crate::store::remove(&tmp.join(f))?;
        fs::write(tmp.join(f), "")?;
    }
    fs::write(
        tmp.join("revive.conf"),
        "d /var/lib/revive 0755 root root -\nd /var/lib/NetworkManager 0700 root root -\nd /etc/NetworkManager/system-connections 0700 root root -\nd /run/dbus 0755 root root -\n",
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edited_files_are_kept() {
        let root = std::env::temp_dir().join(format!("revive-etc-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        assert!(sync(&root).unwrap().is_empty());
        let hosts = root.join("etc/hosts");
        fs::write(&hosts, "10.0.0.1 mine\n").unwrap();
        assert_eq!(sync(&root).unwrap(), ["hosts"]);
        assert_eq!(fs::read_to_string(&hosts).unwrap(), "10.0.0.1 mine\n");
        assert!(
            !root.join("etc/hosts.new").exists(),
            "the default is not new"
        );
        // When the default changes, it is offered once next to the edited file.
        let state = root.join("var/lib/revive/etc.json");
        let mut map: BTreeMap<String, String> =
            serde_json::from_slice(&fs::read(&state).unwrap()).unwrap();
        map.insert("hosts".into(), sum(b"older default"));
        fs::write(&state, serde_json::to_vec(&map).unwrap()).unwrap();
        sync(&root).unwrap();
        assert!(root.join("etc/hosts.new").exists());
        fs::remove_file(root.join("etc/hosts.new")).unwrap();
        assert_eq!(sync(&root).unwrap(), ["hosts"]);
        assert!(!root.join("etc/hosts.new").exists(), "offered only once");
        // An untouched file with an old default is replaced.
        fs::write(root.join("etc/issue"), "old").unwrap();
        let state = root.join("var/lib/revive/etc.json");
        let mut map: BTreeMap<String, String> =
            serde_json::from_slice(&fs::read(&state).unwrap()).unwrap();
        map.insert("issue".into(), sum(b"old"));
        fs::write(&state, serde_json::to_vec(&map).unwrap()).unwrap();
        assert_eq!(sync(&root).unwrap(), ["hosts"]);
        assert_ne!(fs::read_to_string(root.join("etc/issue")).unwrap(), "old");
        fs::remove_dir_all(&root).unwrap();
    }
}
