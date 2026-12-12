// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Simone Nogara (Intarmour®)
//! "Start at login" through the XDG autostart directory.

use std::path::PathBuf;

use crate::config::home;

fn path() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home().join(".config"))
        .join("autostart/tramonto.desktop")
}

pub fn enabled() -> bool {
    std::fs::read_to_string(path())
        .map(|s| !s.contains("Hidden=true"))
        .unwrap_or(false)
}

/// The command to launch: the AppImage itself when running from one.
fn exec() -> String {
    if let Some(a) = std::env::var_os("APPIMAGE") {
        return format!("\"{}\"", a.to_string_lossy());
    }
    match std::env::current_exe() {
        Ok(p) if p.starts_with("/usr") => "tramonto".into(),
        Ok(p) => format!("\"{}\"", p.to_string_lossy()),
        Err(_) => "tramonto".into(),
    }
}

pub fn set(on: bool) -> std::io::Result<()> {
    if !on {
        return match std::fs::remove_file(path()) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            r => r,
        };
    }
    std::fs::create_dir_all(path().parent().unwrap())?;
    std::fs::write(
        path(),
        format!(
            "[Desktop Entry]\nType=Application\nName=Tramonto\nComment=Warm screen at sunset\n\
             Exec={}\nIcon=tramonto\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
            exec()
        ),
    )
}
