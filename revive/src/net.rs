//! Getting online from the rescue system.

use crate::{say, store, sys, ui};
use anyhow::{Context, Result, bail, ensure};
use std::fs;
use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const HOST: &str = "cache.nixos.org";
const WIFI_CONF: &str = "/run/wifi.conf";
const WIFI_PID: &str = "/run/wifi.pid";

pub fn online() -> bool {
    let Ok(found) = (HOST, 443).to_socket_addrs() else {
        return false;
    };
    // The old kind of address first: many networks hand out the new kind (IPv6) without
    // it working, and each of those would take the full time limit.
    let mut all: Vec<_> = found.collect();
    all.sort_by_key(|a| a.is_ipv6());
    all.iter()
        .any(|a| TcpStream::connect_timeout(a, Duration::from_secs(3)).is_ok())
}

/// Encrypted connections fail when the clock is far off, as it is with an empty
/// battery on the mainboard. A plain web answer carries the date.
fn fix_clock() {
    const BUILT: u64 = 1_798_500_000;
    if crate::version::now() > BUILT {
        return;
    }
    // Not following redirects: they lead to an encrypted page, which needs the right time.
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .max_redirects(0)
        .max_redirects_will_error(false)
        .build()
        .new_agent();
    let date = agent
        .get(format!("http://{HOST}/nix-cache-info"))
        .call()
        .ok()
        .and_then(|r| r.headers().get("date")?.to_str().ok().map(str::to_owned));
    if let Some(t) = date.as_deref().and_then(web_date) {
        sys::set_clock(t);
    }
}

/// "Tue, 29 Dec 2026 23:00:00 GMT" in seconds.
fn web_date(s: &str) -> Option<u64> {
    let w: Vec<&str> = s.split_whitespace().collect();
    let [_, day, month, year, time, _] = w[..] else {
        return None;
    };
    const M: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let m = M.iter().position(|x| *x == month)? as i64 + 1;
    let (d, y): (i64, i64) = (day.parse().ok()?, year.parse().ok()?);
    let y = if m <= 2 { y - 1 } else { y };
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let yoe = y.rem_euclid(400);
    let days = y.div_euclid(400) * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    let t: Vec<i64> = time.split(':').filter_map(|p| p.parse().ok()).collect();
    let [h, min, sec] = t[..] else { return None };
    u64::try_from(days * 86400 + h * 3600 + min * 60 + sec).ok()
}

/// Waits a moment for a cable connection, then offers Wi-Fi.
pub fn need_internet() -> Result<()> {
    let begin = Instant::now();
    say!("Looking for an internet connection...");
    while begin.elapsed() < Duration::from_secs(15) {
        if online() {
            say!("Connected to the internet.");
            fix_clock();
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    say!("No connection yet.");
    ensure!(
        !wifi_cards().is_empty(),
        "no internet. Plug in a network cable, or use your phone's USB tethering, and try again"
    );
    wifi()?;
    fix_clock();
    Ok(())
}

fn wifi_cards() -> Vec<String> {
    fs::read_dir("/sys/class/net")
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().join("phy80211").exists())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect()
}

/// wpa_cli prints unusual characters in names as \xNN.
fn unescape(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let hex = b
            .get(i + 2..i + 4)
            .and_then(|h| std::str::from_utf8(h).ok());
        if b[i] == b'\\'
            && b.get(i + 1) == Some(&b'x')
            && let Some(v) = hex.and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(v);
            i += 4;
        } else if b[i] == b'\\' && i + 1 < b.len() {
            out.push(b[i + 1]);
            i += 2;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    out
}

pub fn wifi() -> Result<()> {
    if crate::repair::in_rescue() {
        wifi_rescue()
    } else {
        wifi_installed()
    }
}

/// Splits one line of `nmcli -t`, where a colon inside a value is written \\:.
fn fields(line: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let (Some(n), Some(last)) = (chars.next(), out.last_mut()) {
                    last.push(n);
                }
            }
            ':' => out.push(String::new()),
            c => {
                if let Some(last) = out.last_mut() {
                    last.push(c);
                }
            }
        }
    }
    out
}

/// NetworkManager remembers the network and reconnects by itself from then on.
fn wifi_installed() -> Result<()> {
    ensure!(!wifi_cards().is_empty(), "no Wi-Fi card was found");
    let _ = sys::run("nmcli", &["radio", "wifi", "on"]);
    let mut fresh = false;
    loop {
        say!("Searching for Wi-Fi networks...");
        let list = sys::run(
            "nmcli",
            &[
                "-t",
                "-f",
                "IN-USE,SIGNAL,SECURITY,SSID",
                "device",
                "wifi",
                "list",
                "--rescan",
                if fresh { "yes" } else { "auto" },
            ],
        )?;
        fresh = true;
        let mut nets: Vec<(String, bool, String)> = Vec::new();
        for l in list.lines() {
            let f = fields(l);
            let [used, signal, security, name] = &f[..] else {
                continue;
            };
            if name.is_empty() || nets.iter().any(|n| n.0 == *name) {
                continue;
            }
            let strength = match signal.parse().unwrap_or(0) {
                60..=100 => "strong",
                35..=59 => "okay",
                _ => "weak",
            };
            let locked = !security.is_empty() && security != "--";
            let state = if used == "*" { ", connected" } else { "" };
            nets.push((
                name.clone(),
                locked,
                format!(
                    "{strength}{}{state}",
                    if locked { ", password" } else { ", open" }
                ),
            ));
        }
        let mut items: Vec<(String, String)> =
            nets.iter().map(|n| (n.0.clone(), n.2.clone())).collect();
        items.push(("Search again".into(), String::new()));
        let Some(i) = ui::menu("Choose a network", &items)? else {
            return Ok(());
        };
        let Some((name, locked, _)) = nets.get(i) else {
            continue;
        };
        // A network used before needs no password.
        if sys::run("nmcli", &["-w", "25", "connection", "up", "id", name]).is_ok() {
            ui::good("Connected.");
            return Ok(());
        }
        // The password goes in as input, so other programs cannot see it.
        let secret = if *locked {
            ui::password("Password")? + "\n"
        } else {
            String::new()
        };
        say!("Connecting...");
        match sys::feed(
            "nmcli",
            &["-w", "40", "--ask", "device", "wifi", "connect", name],
            &secret,
        ) {
            Ok(_) => {
                ui::good("Connected. This PC will use this network by itself from now on.");
                return Ok(());
            }
            Err(e) => {
                let _ = sys::run("nmcli", &["connection", "delete", "id", name]);
                ui::bad(&format!(
                    "That did not work. Check the password, or move closer to the router.\n     {e:#}"
                ));
            }
        }
    }
}

/// Ends an earlier attempt completely, so the next one starts clean.
fn stop_wifi() {
    let pid = fs::read_to_string(WIFI_PID)
        .ok()
        .and_then(|p| p.trim().parse::<i32>().ok());
    if let Some(pid) = pid.filter(|p| *p > 1) {
        for signal in [libc::SIGTERM, libc::SIGKILL] {
            // SAFETY: only sends a signal to the process we started.
            unsafe { libc::kill(pid, signal) };
            for _ in 0..20 {
                if !Path::new(&format!("/proc/{pid}")).exists() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }
    let _ = fs::remove_file(WIFI_PID);
    let _ = fs::remove_dir_all("/run/wpa");
}

fn start_wifi(card: &str, conf: &str) -> Result<()> {
    store::write_atomic(Path::new(WIFI_CONF), conf.as_bytes())?;
    fs::set_permissions(
        WIFI_CONF,
        std::os::unix::fs::PermissionsExt::from_mode(0o600),
    )?;
    stop_wifi();
    // The control tool keeps its own files here and does not create the folder.
    fs::create_dir_all("/run/wpa_supplicant/client")?;
    sys::run(
        "wpa_supplicant",
        &["-B", "-qq", "-P", WIFI_PID, "-i", card, "-c", WIFI_CONF],
    )?;
    Ok(())
}

/// One network from a NetworkManager file, as a block for wpa_supplicant.
fn from_saved(text: &str) -> Option<String> {
    let get = |k: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(k)?.strip_prefix('='))
            .map(str::trim)
    };
    let ssid = get("ssid")?;
    let numbers: Option<Vec<u8>> = ssid
        .trim_end_matches(';')
        .split(';')
        .map(|n| n.parse().ok())
        .collect();
    let bytes = numbers
        .filter(|_| ssid.contains(';'))
        .unwrap_or_else(|| ssid.as_bytes().to_vec());
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    let secret = match get("psk") {
        Some(p) => {
            let p = p.replace("\\\\", "\\");
            if p.contains('"') {
                return None;
            }
            format!("psk=\"{p}\"\nkey_mgmt=WPA-PSK SAE\nieee80211w=1\nsae_password=\"{p}\"\n")
        }
        None => "key_mgmt=NONE\n".into(),
    };
    Some(format!("network={{\nssid={hex}\nscan_ssid=1\n{secret}}}\n"))
}

/// Goes online with the Wi-Fi networks the installed system knows, without asking.
pub fn use_saved(root: &Path) {
    let Some(card) = wifi_cards().into_iter().next() else {
        return;
    };
    let mut conf = "ctrl_interface=/run/wpa\nupdate_config=0\n".to_owned();
    let dir = root.join("etc/NetworkManager/system-connections");
    let known: Vec<String> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| from_saved(&fs::read_to_string(e.path()).ok()?))
        .collect();
    if known.is_empty() {
        return;
    }
    say!("Connecting to your saved Wi-Fi...");
    conf += &known.concat();
    if start_wifi(&card, &conf).is_err() {
        return;
    }
    let begin = Instant::now();
    while begin.elapsed() < Duration::from_secs(40) && !online() {
        std::thread::sleep(Duration::from_millis(700));
    }
}

fn wifi_rescue() -> Result<()> {
    let card = wifi_cards()
        .into_iter()
        .next()
        .context("no Wi-Fi card was found")?;
    let base = "ctrl_interface=/run/wpa\nupdate_config=0\n";
    let start = |conf: &str| start_wifi(&card, conf);
    let cli = |args: &[&str]| -> Result<String> {
        let mut all = vec!["-p", "/run/wpa", "-i", &card];
        all.extend(args);
        sys::run("wpa_cli", &all)
    };
    start(base)?;
    loop {
        say!("Searching for Wi-Fi networks...");
        // Slow cards need a while, so this waits for networks and not for a fixed time.
        let begin = Instant::now();
        let mut found = 0;
        let list = loop {
            // Refused while the card is still busy with the last search.
            let _ = cli(&["scan"]);
            std::thread::sleep(Duration::from_secs(2));
            let list = cli(&["scan_results"])?;
            let n = list.lines().count();
            if (n > 1 && n == found) || begin.elapsed() > Duration::from_secs(20) {
                break list;
            }
            found = n;
        };
        let mut nets: Vec<(String, i32, bool)> = Vec::new();
        for l in list.lines().skip(1) {
            let c: Vec<&str> = l.splitn(5, '\t').collect();
            let [_, _, signal, flags, name] = c[..] else {
                continue;
            };
            if !name.is_empty() && !nets.iter().any(|n| n.0 == name) {
                nets.push((
                    name.to_owned(),
                    signal.parse().unwrap_or(-99),
                    flags.contains("WPA"),
                ));
            }
        }
        nets.sort_by_key(|n| -n.1);
        let mut items: Vec<(String, String)> = nets
            .iter()
            .map(|(n, s, lock)| {
                let strength = match s {
                    -60..=0 => "strong",
                    -75..=-61 => "okay",
                    _ => "weak",
                };
                let name = String::from_utf8_lossy(&unescape(n)).into_owned();
                (
                    name,
                    format!("{strength}{}", if *lock { ", password" } else { ", open" }),
                )
            })
            .collect();
        items.push(("Search again".into(), String::new()));
        let Some(i) = ui::menu("Choose a network", &items)? else {
            bail!("no network was chosen");
        };
        let Some((name, _, locked)) = nets.get(i) else {
            continue;
        };
        let raw = unescape(name);
        let hex: String = raw.iter().map(|b| format!("{b:02x}")).collect();
        let secret = if *locked {
            let p = ui::password("Password")?;
            if !(8..=63).contains(&p.len()) || p.contains('"') || p.contains('\n') {
                ui::bad("Wi-Fi passwords have 8 to 63 characters.");
                continue;
            }
            format!("psk=\"{p}\"\nkey_mgmt=WPA-PSK SAE\nieee80211w=1\nsae_password=\"{p}\"\n")
        } else {
            "key_mgmt=NONE\n".to_owned()
        };
        start(&format!(
            "{base}network={{\nssid={hex}\nscan_ssid=1\n{secret}}}\n"
        ))?;
        say!("Connecting...");
        let begin = Instant::now();
        let mut joined = None;
        let problem = loop {
            if online() {
                ui::good("Connected.");
                return Ok(());
            }
            if cli(&["list_networks"]).is_ok_and(|l| l.contains("TEMP-DISABLED")) {
                break "The password is wrong.";
            }
            if joined.is_none() && cli(&["status"]).is_ok_and(|s| s.contains("wpa_state=COMPLETED"))
            {
                joined = Some(Instant::now());
            }
            match joined {
                Some(t) if t.elapsed() > Duration::from_secs(30) => {
                    break "The Wi-Fi works, but the router has no internet connection.";
                }
                None if begin.elapsed() > Duration::from_secs(40) => {
                    break "The router did not let this PC in. Check the password, or move closer.";
                }
                _ => std::thread::sleep(Duration::from_millis(700)),
            }
        };
        ui::bad(problem);
    }
}

/// The network used here, for the installed system, so nobody types it twice.
pub fn saved_wifi() -> Option<(PathBuf, String)> {
    let text = fs::read_to_string(WIFI_CONF).ok()?;
    let get = |k: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(k)?.strip_prefix('='))
    };
    let hex = get("ssid")?;
    let bytes: Vec<u8> = (0..hex.len())
        .step_by(2)
        .filter_map(|i| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok())
        .collect();
    let list: String = bytes.iter().map(|b| format!("{b};")).collect();
    let mut s = format!(
        "[connection]\nid=Home Wi-Fi\ntype=wifi\n\n[wifi]\nmode=infrastructure\nssid={list}\n"
    );
    if let Some(p) = get("psk") {
        let p = p.trim_matches('"').replace('\\', "\\\\");
        s += &format!("\n[wifi-security]\nkey-mgmt=wpa-psk\npsk={p}\n");
    }
    s += "\n[ipv4]\nmethod=auto\n\n[ipv6]\nmethod=auto\n";
    Some((
        "etc/NetworkManager/system-connections/home-wifi.nmconnection".into(),
        s,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_networks_are_understood() {
        let a =
            from_saved("[wifi]\nssid=Home Wi-Fi\n[wifi-security]\npsk=correct horse\n").unwrap();
        let b = from_saved("ssid=72;111;109;101;32;\n").unwrap();
        assert!(a.contains("ssid=486f6d652057692d4669\n") && a.contains("psk=\"correct horse\""));
        assert!(b.contains("ssid=486f6d6520\n") || b.contains("key_mgmt=NONE"));
        assert!(from_saved("[connection]\ntype=ethernet\n").is_none());
    }

    #[test]
    fn dates_and_names() {
        assert_eq!(
            web_date("Wed, 30 Dec 2026 00:00:00 GMT"),
            Some(1_798_588_800)
        );
        assert_eq!(web_date("Tue, 29 Feb 2000 01:00:00 GMT"), Some(951_786_000));
        assert_eq!(web_date("nonsense"), None);
        assert_eq!(
            fields(r"*:80:WPA2:My\:Net\\x"),
            ["*", "80", "WPA2", r"My:Net\x"]
        );
        assert_eq!(unescape(r"caf\xc3\xa9 \\ x"), "café \\ x".as_bytes());
    }
}
