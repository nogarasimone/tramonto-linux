// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Simone Nogara (Intarmour®)
//! Local control socket: `tramonto warmer`, `tramonto pause 60`… talk to the running app.
//! Bind these commands to keyboard shortcuts in your desktop's settings.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Sender};
use std::time::Duration;

use crate::engine::{Cmd, Msg};

pub fn socket_path() -> PathBuf {
    match std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
    {
        Some(d) => d.join("tramonto.sock"),
        None => PathBuf::from(format!("/tmp/tramonto-{}.sock", unsafe { libc::getuid() })),
    }
}

pub fn parse(words: &[String]) -> Result<Cmd, String> {
    let w: Vec<&str> = words.iter().map(|s| s.as_str()).collect();
    Ok(match w.as_slice() {
        ["toggle"] => Cmd::Toggle,
        ["on"] => Cmd::SetEnabled(true),
        ["off"] => Cmd::SetEnabled(false),
        ["warmer"] => Cmd::Nudge(-300.0),
        ["cooler"] => Cmd::Nudge(300.0),
        ["reset"] => Cmd::ResetOffset,
        ["pause"] => Cmd::Pause(3600),
        ["pause", "sunrise"] => Cmd::PauseUntilSunrise,
        ["pause", m] => Cmd::Pause(
            m.parse::<u64>()
                .map_err(|_| format!("pause: minutes expected, got {m}"))?
                .max(1)
                * 60,
        ),
        ["resume"] => Cmd::Resume,
        ["status"] => Cmd::Status,
        ["quit"] => Cmd::Quit,
        _ => return Err(format!("unknown command: {}", w.join(" "))),
    })
}

/// Sends a command to the running instance. Err(None) = nothing is running.
pub fn send(line: &str) -> Result<String, Option<String>> {
    let mut s = UnixStream::connect(socket_path()).map_err(|_| None)?;
    s.set_read_timeout(Some(Duration::from_secs(5))).ok();
    writeln!(s, "{line}").map_err(|e| Some(e.to_string()))?;
    let mut reply = String::new();
    BufReader::new(s)
        .read_line(&mut reply)
        .map_err(|e| Some(e.to_string()))?;
    Ok(reply.trim().to_string())
}

pub fn is_running() -> bool {
    UnixStream::connect(socket_path()).is_ok()
}

pub fn serve(tx: Sender<Msg>) -> std::io::Result<()> {
    let path = socket_path();
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path)?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut line = String::new();
            let mut reader = BufReader::new(&stream);
            if reader.read_line(&mut line).is_err() {
                continue;
            }
            let words: Vec<String> = line.split_whitespace().map(String::from).collect();
            let reply = match parse(&words) {
                Ok(cmd) => {
                    let (rtx, rrx) = channel();
                    if tx.send(Msg::Cmd(cmd, Some(rtx))).is_err() {
                        break;
                    }
                    rrx.recv_timeout(Duration::from_secs(4))
                        .unwrap_or_else(|_| "timeout".into())
                }
                Err(e) => format!("error: {e}"),
            };
            let mut w = &stream;
            let _ = writeln!(w, "{reply}");
        }
    });
    Ok(())
}

pub fn cleanup() {
    let _ = std::fs::remove_file(socket_path());
}
