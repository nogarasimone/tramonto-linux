// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Simone Nogara (Intarmour®)
//! KDE Plasma (X11 and Wayland): KWin's Night Light, set to "constant" mode, with
//! Tramonto moving its temperature. KWin does not let other clients set gamma on Wayland.
//! Settings live in kwinrc [NightColor]; KWin reloads them on org.kde.KWin.reconfigure.

use std::collections::BTreeMap;

use super::{has_cmd, run, saved, Backend};

const KEYS: [&str; 3] = ["Active", "Mode", "NightTemperature"];
const SAVE: &str = "kde-night-light.saved";
/// Marker for "key was not set", so restore deletes it instead of writing a value.
const UNSET: &str = "\u{1}unset";

pub struct Kde {
    write_cmd: &'static str,
    read_cmd: &'static str,
    original: BTreeMap<String, String>,
    target: Option<u32>,
}

impl Kde {
    pub fn new() -> Result<Kde, String> {
        let (read_cmd, write_cmd) = if has_cmd("kwriteconfig6") && has_cmd("kreadconfig6") {
            ("kreadconfig6", "kwriteconfig6")
        } else if has_cmd("kwriteconfig5") && has_cmd("kreadconfig5") {
            ("kreadconfig5", "kwriteconfig5")
        } else {
            return Err("KDE: kwriteconfig6/kreadconfig6 not found".into());
        };
        if !has_cmd("dbus-send") && !has_cmd("qdbus6") && !has_cmd("qdbus") {
            return Err("KDE: dbus-send not found".into());
        }
        let mut k = Kde {
            write_cmd,
            read_cmd,
            original: BTreeMap::new(),
            target: None,
        };
        k.original = match saved::load(SAVE) {
            Some(m) => m,
            None => {
                let mut m = BTreeMap::new();
                for key in KEYS {
                    let v = k.read(key)?;
                    m.insert(
                        key.to_string(),
                        if v.is_empty() { UNSET.to_string() } else { v },
                    );
                }
                saved::store(SAVE, &m);
                m
            }
        };
        Ok(k)
    }

    fn read(&self, key: &str) -> Result<String, String> {
        run(
            self.read_cmd,
            &["--file", "kwinrc", "--group", "NightColor", "--key", key],
        )
    }

    fn write_key(&self, key: &str, value: &str) -> Result<(), String> {
        if value == UNSET {
            return run(
                self.write_cmd,
                &[
                    "--file",
                    "kwinrc",
                    "--group",
                    "NightColor",
                    "--key",
                    key,
                    "--delete",
                ],
            )
            .map(|_| ());
        }
        run(
            self.write_cmd,
            &[
                "--file",
                "kwinrc",
                "--group",
                "NightColor",
                "--key",
                key,
                value,
            ],
        )
        .map(|_| ())
    }

    fn reconfigure(&self) -> Result<(), String> {
        if has_cmd("dbus-send") {
            run(
                "dbus-send",
                &[
                    "--session",
                    "--type=method_call",
                    "--dest=org.kde.KWin",
                    "/KWin",
                    "org.kde.KWin.reconfigure",
                ],
            )
            .map(|_| ())
        } else {
            let q = if has_cmd("qdbus6") { "qdbus6" } else { "qdbus" };
            run(q, &["org.kde.KWin", "/KWin", "reconfigure"]).map(|_| ())
        }
    }

    fn write(&self) -> Result<(), String> {
        match self.target {
            None => self.write_key("Active", "false")?,
            Some(k) => {
                self.write_key("Mode", "Constant")?;
                self.write_key("NightTemperature", &k.to_string())?;
                self.write_key("Active", "true")?;
            }
        }
        self.reconfigure()
    }
}

impl Backend for Kde {
    fn name(&self) -> String {
        "KDE Night Light".into()
    }

    fn apply(&mut self, kelvin: f64, force: bool) -> Result<(), String> {
        let want = if kelvin >= 6450.0 {
            None
        } else {
            Some(kelvin.round().max(1000.0) as u32)
        };
        // Every write makes KWin reload its configuration: skip steps nobody can see.
        let changed = match (self.target, want) {
            (Some(a), Some(b)) => a.abs_diff(b) >= 50,
            (a, b) => a != b,
        };
        if !changed && !force {
            return Ok(());
        }
        self.target = want;
        self.write()
    }

    fn watchdog(&mut self) -> Result<bool, String> {
        let active = self.read("Active")? == "true";
        let ok = match self.target {
            None => !active,
            Some(k) => {
                active
                    && self.read("Mode")? == "Constant"
                    && self
                        .read("NightTemperature")?
                        .parse::<u32>()
                        .map(|t| t.abs_diff(k) < 50)
                        .unwrap_or(false)
            }
        };
        if ok {
            return Ok(false);
        }
        self.write()?;
        Ok(true)
    }

    fn restore(&mut self) {
        for key in KEYS {
            if let Some(v) = self.original.get(key) {
                let _ = self.write_key(key, v);
            }
        }
        let _ = self.reconfigure();
        saved::clear(SAVE);
    }

    fn watchdog_interval(&self) -> u64 {
        5
    }

    fn can_animate(&self) -> bool {
        false
    }
}
