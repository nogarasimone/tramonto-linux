// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Simone Nogara (Intarmour®)
//! Colour backends. Linux has no single way to tint the screen:
//! - GNOME (X11 and Wayland): drive GNOME's own Night Light through gsettings.
//! - KDE Plasma (X11 and Wayland): drive KWin's Night Light through kwinrc + D-Bus.
//! - wlroots compositors (Sway, Hyprland, river, Wayfire…): wlr-gamma-control protocol.
//! - Any other X11 desktop: per-CRTC gamma ramps through XRandR.

mod gnome;
mod kde;
mod wlr;
mod x11;

use std::process::Command;

pub trait Backend: Send {
    /// Human-readable name shown in the menu.
    fn name(&self) -> String;
    /// Show `kelvin` on every display. `force` rewrites even if nothing seems to have changed.
    fn apply(&mut self, kelvin: f64, force: bool) -> Result<(), String>;
    /// Called every few seconds: re-applies if someone else changed the colours or a
    /// display was plugged in. Returns true if it had to re-apply.
    fn watchdog(&mut self) -> Result<bool, String>;
    /// Put everything back as it was before Tramonto started.
    fn restore(&mut self);
    /// Seconds between watchdog checks.
    fn watchdog_interval(&self) -> u64 {
        3
    }
    /// True when short fades can be drawn step by step (gamma backends).
    fn can_animate(&self) -> bool {
        true
    }
}

fn desktop() -> String {
    std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_uppercase()
}

pub(crate) fn has_cmd(cmd: &str) -> bool {
    std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).any(|d| d.join(cmd).is_file()))
        .unwrap_or(false)
}

pub(crate) fn run(cmd: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(cmd)
        .args(args)
        .output()
        .map_err(|e| format!("{cmd}: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "{cmd} {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Picks the backend for this session. `pref` is the config value (auto, gnome, kde, wlroots, x11).
pub fn detect(pref: &str) -> Result<Box<dyn Backend>, String> {
    let forced = std::env::var("TRAMONTO_BACKEND")
        .ok()
        .filter(|s| !s.is_empty());
    let pref = forced.as_deref().unwrap_or(pref);
    match pref {
        "gnome" => return Ok(Box::new(gnome::Gnome::new()?)),
        "kde" => return Ok(Box::new(kde::Kde::new()?)),
        "wlroots" | "wlr" => return Ok(Box::new(wlr::Wlr::new()?)),
        "x11" => return Ok(Box::new(x11::X11::new()?)),
        _ => {}
    }
    let d = desktop();
    let mut errors = Vec::new();
    if ["GNOME", "PANTHEON", "BUDGIE"]
        .iter()
        .any(|k| d.contains(k))
    {
        match gnome::Gnome::new() {
            Ok(b) => return Ok(Box::new(b)),
            Err(e) => errors.push(e),
        }
    }
    if d.contains("KDE") {
        match kde::Kde::new() {
            Ok(b) => return Ok(Box::new(b)),
            Err(e) => errors.push(e),
        }
    }
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        match wlr::Wlr::new() {
            Ok(b) => return Ok(Box::new(b)),
            Err(e) => errors.push(e),
        }
    }
    // Under Wayland, X11 gamma would only reach XWayland and change nothing on screen.
    if std::env::var_os("WAYLAND_DISPLAY").is_none() && std::env::var_os("DISPLAY").is_some() {
        match x11::X11::new() {
            Ok(b) => return Ok(Box::new(b)),
            Err(e) => errors.push(e),
        }
    }
    if errors.is_empty() {
        errors
            .push("no graphical session found (neither WAYLAND_DISPLAY nor DISPLAY is set)".into());
    }
    Err(errors.join("; "))
}

/// Values saved before Tramonto changes a desktop setting, kept on disk so that
/// a crash or power cut never leaves the user's own Night Light settings behind.
pub(crate) mod saved {
    use crate::config::state_dir;
    use std::collections::BTreeMap;

    pub fn load(name: &str) -> Option<BTreeMap<String, String>> {
        let text = std::fs::read_to_string(state_dir().join(name)).ok()?;
        let map: BTreeMap<String, String> = text
            .lines()
            .filter_map(|l| {
                l.split_once('=')
                    .map(|(k, v)| (k.to_string(), v.to_string()))
            })
            .collect();
        (!map.is_empty()).then_some(map)
    }

    pub fn store(name: &str, map: &BTreeMap<String, String>) {
        let _ = std::fs::create_dir_all(state_dir());
        let body: String = map.iter().map(|(k, v)| format!("{k}={v}\n")).collect();
        let _ = std::fs::write(state_dir().join(name), body);
    }

    pub fn clear(name: &str) {
        let _ = std::fs::remove_file(state_dir().join(name));
    }
}
