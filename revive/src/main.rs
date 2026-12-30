//! One small program for everything ReviveOS does itself: starting the PC, managing
//! packages, installing and repairing. Its name decides which part runs.

use revive::{
    activate, addon, auto, boot, chess, closed, desktop, docs, files, fill, guard, init, kit,
    modules, music, net, pkg, preview, record, repair, screen, setup, splash, sys, term, ui,
    version,
};
use std::path::Path;

const HELP: &str = "revive: repair and look after this system

  revive             menu
  revive repair      find out what is wrong and fix it
  revive fix-boot    rebuild everything needed to start
  revive undo        go back to an earlier version
  revive check       find and fix damaged packages and settings
  revive wifi        connect to Wi-Fi
  revive setup       install ReviveOS (rescue system)
  revive rescue      restart into the rescue system
  revive addon       add things to the desktop, or write your own
  revive docs        the handbook, also without internet

To install software, use pkg.";

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let name = args
        .first()
        .and_then(|a| Path::new(a).file_name()?.to_str())
        .unwrap_or("revive");
    let rest = args.get(1..).unwrap_or_default();
    if name == "init" && std::process::id() == 1 {
        init::run();
    }
    let result = match name {
        "modprobe" => init::modprobe(rest),
        "pkg" => pkg::main(rest),
        _ => match rest.split_first().map(|(c, r)| (c.as_str(), r)) {
            None => repair::menu(false),
            // Asking how it works must not start anything.
            Some((_, [only])) if only == "--help" || only == "-h" => {
                println!("{HELP}");
                Ok(())
            }
            Some(("rescue-menu", _)) => repair::menu(true),
            Some(("repair", _)) => auto::main(),
            Some(("fix-boot", _)) => repair::fix_boot(),
            Some(("undo", _)) => repair::undo(),
            Some(("check", _)) => repair::check(),
            Some(("wifi", _)) => net::wifi(),
            Some(("setup", r)) => setup::main(r),
            Some(("rescue", _)) => repair::restart_rescue(),
            Some(("history", _)) => pkg::main(&["history".into()]),
            Some(("fix-users", _)) => repair::fix_users(),
            // Used by the system itself.
            Some(("activate-boot", r)) => match r.first().and_then(|n| n.parse().ok()) {
                Some(n) => init::activate_boot(n),
                None => Err(anyhow::anyhow!("no version number")),
            },
            Some(("activate-install", r)) => match r.first().and_then(|n| n.parse().ok()) {
                Some(n) => activate::at_install(n),
                None => Err(anyhow::anyhow!("no version number")),
            },
            Some(("boot-ok", _)) => activate::boot_ok(),
            Some(("trial-failed", r)) => {
                let emergency = r.first().is_some_and(|a| a == "emergency");
                splash::stop(false);
                if emergency || boot::on_trial() || auto::pending() {
                    auto::record_failure(if emergency {
                        "the start stopped in emergency mode"
                    } else {
                        "the start took longer than 5 minutes"
                    });
                    boot::give_up();
                }
                Ok(())
            }
            Some(("splash-stop", _)) => {
                splash::stop(false);
                // The login screen starts with a fresh text screen and its tiny font.
                if screen::is_console(0) {
                    let _ = screen::send(&screen::normal());
                    screen::readable_font(0);
                }
                Ok(())
            }
            Some(("session", _)) => desktop::session(),
            Some(("desk", r)) => desktop::run(r),
            Some(("kit", r)) => kit::main(r),
            Some(("addon", r)) => addon::main(r),
            Some(("docs", r)) => docs::command(r),
            Some(("app", r)) => desktop::app(r),
            Some(("make-version", r)) => {
                version::System::new(r.first().map_or("/", String::as_str))
                    .make_from(std::io::stdin())
            }
            Some(("inside", r)) => closed::enter(r),
            Some(("guard", _)) => guard::run(),
            Some(("files", r)) => files::main(r),
            Some(("chess-host", _)) => chess::host(),
            Some(("window-picture", [app, title, nth, out])) => {
                preview::take(app, title, nth.parse().unwrap_or(0), Path::new(out))
            }
            Some(("paint-fill", r)) => fill::command(r),
            Some(("record-host", [file])) => record::host(Path::new(file)),
            Some(("music-host", _)) => music::host(),
            Some(("music-link", _)) => music::link(),
            Some(("music", r)) => music::command(r),
            Some(("term-host", r)) => term::host(r),
            Some(("choke", r)) => guard::send(r),
            Some(("rescue-start", _)) => init::rescue_start(),
            Some(("rescue-shell", _)) => init::rescue_shell(),
            Some(("hotplug", _)) => modules::hotplug(Path::new("/")),
            Some(("help" | "--help" | "-h", _)) => {
                println!("{HELP}");
                Ok(())
            }
            Some((other, _)) => Err(anyhow::anyhow!(
                "unknown command {other}. Try `revive help`."
            )),
        },
    };
    if let Err(e) = result {
        ui::bad(&format!("{e:#}"));
        if std::process::id() == 1 {
            let _ = sys::reboot(false);
        }
        std::process::exit(1);
    }
}
