// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Simone Nogara (Intarmour®)
//! Tramonto™ for Linux by Intarmour®: the screen warms up at sunset.

mod autostart;
mod backend;
mod color;
mod config;
mod engine;
mod i18n;
mod ipc;
mod location;
mod schedule;
mod solar;
mod tray;

use std::sync::mpsc::channel;

use chrono::Local;
use ksni::blocking::TrayMethods;

use crate::config::Config;
use crate::engine::{Cmd, Engine, Msg};

const HELP: &str = "Tramonto™ by Intarmour®: warm screen at sunset.

Usage:
  tramonto                 start (tray icon); does nothing if already running
  tramonto toggle|on|off   switch Tramonto on or off
  tramonto warmer|cooler   adjust by 300 K until the next day/night change
  tramonto reset           drop the manual adjustment
  tramonto pause [MIN|sunrise]   pause (default 60 minutes)
  tramonto resume          end the pause
  tramonto status          what Tramonto is doing now
  tramonto quit            quit and restore the normal colours
  tramonto doctor          check which colour control works on this desktop
  tramonto --no-tray       run without a tray icon

Keyboard shortcuts: bind the commands above (e.g. `tramonto warmer`)
in your desktop's keyboard settings.
Settings: ~/.config/tramonto/config.toml
https://get-tramonto.app · support@intarmour.com";

fn doctor() {
    let cfg = Config::load();
    println!("Tramonto {} (Linux)", env!("CARGO_PKG_VERSION"));
    println!(
        "Session:   XDG_CURRENT_DESKTOP={} XDG_SESSION_TYPE={} WAYLAND_DISPLAY={} DISPLAY={}",
        std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default(),
        std::env::var("XDG_SESSION_TYPE").unwrap_or_default(),
        std::env::var("WAYLAND_DISPLAY").unwrap_or_default(),
        std::env::var("DISPLAY").unwrap_or_default()
    );
    if ipc::is_running() {
        println!(
            "Running:   yes ({})",
            ipc::send("status").unwrap_or_default()
        );
        println!("Backend:   (skipped: quit Tramonto to test colour control)");
    } else {
        println!("Running:   no");
        match backend::detect(&cfg.backend) {
            Ok(mut b) => {
                println!("Backend:   {} ✓", b.name());
                b.restore();
            }
            Err(e) => println!("Backend:   none ✗ ({e})"),
        }
    }
    let place = engine::resolve_place(&cfg);
    println!(
        "Time zone: {}",
        location::system_zone().unwrap_or_else(|| "?".into())
    );
    println!(
        "Location:  {} ({:.2}, {:.2})",
        place.name, place.latitude, place.longitude
    );
    let p = cfg.params(place.latitude, place.longitude);
    let now = Local::now();
    let (rise, set) = p.sun_times(&Local, now.date_naive());
    let s = p.state(&now);
    println!(
        "Today:     sunrise {} · sunset {}{}",
        engine::time_str(&rise),
        engine::time_str(&set),
        if s.solar_fallback {
            " (polar: fixed times)"
        } else {
            ""
        }
    );
    println!("Now:       {:.0} K ({:?})", s.kelvin, s.phase());
    println!("Settings:  {}", config::path().display());
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let first_run = !config::path().exists();
    let cfg = Config::load();
    i18n::init(&cfg.language);

    let mut no_tray = false;
    match args.first().map(String::as_str) {
        None | Some("run") => {}
        Some("--no-tray") => no_tray = true,
        Some("-h") | Some("--help") | Some("help") => {
            println!("{HELP}");
            return;
        }
        Some("-V") | Some("--version") | Some("version") => {
            println!("tramonto {}", env!("CARGO_PKG_VERSION"));
            return;
        }
        Some("doctor") => {
            doctor();
            return;
        }
        Some(_) => {
            if let Err(e) = ipc::parse(&args) {
                eprintln!("tramonto: {e}\n\n{HELP}");
                std::process::exit(2);
            }
            match ipc::send(&args.join(" ")) {
                Ok(reply) => println!("{reply}"),
                Err(None) => {
                    eprintln!("tramonto: not running (start it with `tramonto`)");
                    std::process::exit(1);
                }
                Err(Some(e)) => {
                    eprintln!("tramonto: {e}");
                    std::process::exit(1);
                }
            }
            return;
        }
    }

    if ipc::is_running() {
        println!(
            "Tramonto is already running: {}",
            ipc::send("status").unwrap_or_default()
        );
        return;
    }
    if first_run {
        let _ = cfg.save();
        let _ = autostart::set(true);
    }

    let (tx, rx) = channel::<Msg>();
    if let Err(e) = ipc::serve(tx.clone()) {
        eprintln!("tramonto: control socket unavailable: {e}");
    }

    // Quit cleanly (colours restored) on logout, Ctrl+C and `kill`.
    let sig_tx = tx.clone();
    if let Ok(mut signals) = signal_hook::iterator::Signals::new([
        signal_hook::consts::SIGTERM,
        signal_hook::consts::SIGINT,
        signal_hook::consts::SIGHUP,
    ]) {
        std::thread::spawn(move || {
            if signals.forever().next().is_some() {
                let _ = sig_tx.send(Msg::Cmd(Cmd::Quit, None));
            }
        });
    }

    let handle = if no_tray {
        None
    } else {
        let t = tray::Tray {
            snap: Default::default(),
            tx: tx.clone(),
        };
        match t.assume_sni_available(true).spawn() {
            Ok(h) => Some(h),
            Err(e) => {
                eprintln!("tramonto: no tray icon ({e}); use the `tramonto` commands instead");
                None
            }
        }
    };
    let h2 = handle.clone();
    let engine = Engine::new(
        cfg,
        Box::new(move |snap| {
            if let Some(h) = &h2 {
                h.update(|t: &mut tray::Tray| t.snap = snap);
            }
        }),
    );
    drop(tx);
    engine.run(rx);
    if let Some(h) = handle {
        h.shutdown().wait();
    }
    ipc::cleanup();
}
