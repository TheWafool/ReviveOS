//! Getting online from the rescue system.

use crate::{store, sys, ui};
use anyhow::{Context, Result, bail, ensure};
use std::fs;
use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const HOST: &str = "cache.nixos.org";
const WIFI_CONF: &str = "/run/wifi.conf";

pub fn online() -> bool {
    (HOST, 443).to_socket_addrs().is_ok_and(|mut a| {
        a.any(|a| TcpStream::connect_timeout(&a, Duration::from_secs(3)).is_ok())
    })
}

/// Encrypted connections fail when the clock is far off, as it is with an empty
/// battery on the mainboard. A plain web answer carries the date.
fn fix_clock() {
    const BUILT: u64 = 1_798_500_000;
    if crate::version::now() > BUILT {
        return;
    }
    let date = store::agent()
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
    print!("Looking for an internet connection... ");
    std::io::Write::flush(&mut std::io::stdout())?;
    while begin.elapsed() < Duration::from_secs(15) {
        if online() {
            println!("connected.");
            fix_clock();
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    println!("none yet.");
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
    let card = wifi_cards()
        .into_iter()
        .next()
        .context("no Wi-Fi card was found")?;
    let base = "ctrl_interface=/run/wpa\nupdate_config=0\n";
    let start = |conf: &str| -> Result<()> {
        store::write_atomic(Path::new(WIFI_CONF), conf.as_bytes())?;
        fs::set_permissions(
            WIFI_CONF,
            std::os::unix::fs::PermissionsExt::from_mode(0o600),
        )?;
        let _ = sys::run("wpa_cli", &["-p", "/run/wpa", "-i", &card, "terminate"]);
        std::thread::sleep(Duration::from_millis(500));
        sys::run("wpa_supplicant", &["-B", "-i", &card, "-c", WIFI_CONF])?;
        Ok(())
    };
    let cli = |args: &[&str]| -> Result<String> {
        let mut all = vec!["-p", "/run/wpa", "-i", &card];
        all.extend(args);
        sys::run("wpa_cli", &all)
    };
    start(base)?;
    loop {
        println!("Searching for Wi-Fi networks...");
        cli(&["scan"])?;
        std::thread::sleep(Duration::from_secs(4));
        let mut nets: Vec<(String, i32, bool)> = Vec::new();
        for l in cli(&["scan_results"])?.lines().skip(1) {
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
        println!("Connecting...");
        let begin = Instant::now();
        while begin.elapsed() < Duration::from_secs(25) {
            if online() {
                ui::good("Connected.");
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(700));
        }
        ui::bad("That did not work. Check the password, or move closer to the router.");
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
    fn dates_and_names() {
        assert_eq!(
            web_date("Wed, 30 Dec 2026 00:00:00 GMT"),
            Some(1_798_588_800)
        );
        assert_eq!(web_date("Tue, 29 Feb 2000 01:00:00 GMT"), Some(951_786_000));
        assert_eq!(web_date("nonsense"), None);
        assert_eq!(unescape(r"caf\xc3\xa9 \\ x"), "café \\ x".as_bytes());
    }
}
