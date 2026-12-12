// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Simone Nogara (Intarmour®)
//! GNOME (also Budgie, Pantheon): GNOME's Night Light driven through gsettings.
//! Mutter does not expose gamma to other clients on Wayland, so this is the supported path.
//! Night Light is set to "always on" (from == to, since GNOME 3.32) and Tramonto moves its
//! temperature through the day; the user's own settings come back on quit.

use std::collections::BTreeMap;

use super::{has_cmd, run, saved, Backend};

const SCHEMA: &str = "org.gnome.settings-daemon.plugins.color";
const KEYS: [&str; 5] = [
    "night-light-enabled",
    "night-light-schedule-automatic",
    "night-light-schedule-from",
    "night-light-schedule-to",
    "night-light-temperature",
];
const SAVE: &str = "gnome-night-light.saved";

pub struct Gnome {
    original: BTreeMap<String, String>,
    /// What we last wrote: None = neutral (Night Light off).
    target: Option<u32>,
    owned: bool,
}

fn get(key: &str) -> Result<String, String> {
    run("gsettings", &["get", SCHEMA, key])
}

fn set(key: &str, value: &str) -> Result<(), String> {
    run("gsettings", &["set", SCHEMA, key, value]).map(|_| ())
}

/// "uint32 3400" -> 3400
fn parse_u32(s: &str) -> Option<u32> {
    s.split_whitespace().last()?.parse().ok()
}

impl Gnome {
    pub fn new() -> Result<Gnome, String> {
        if !has_cmd("gsettings") {
            return Err("GNOME: gsettings not found".into());
        }
        let keys = run("gsettings", &["list-keys", SCHEMA]).map_err(|_| {
            "GNOME: Night Light settings not found (gnome-settings-daemon missing?)".to_string()
        })?;
        if !keys.lines().any(|k| k.trim() == "night-light-temperature") {
            return Err("GNOME: this version has no Night Light".into());
        }
        // A file left by a previous run that did not quit cleanly holds the real originals.
        let original = match saved::load(SAVE) {
            Some(m) => m,
            None => {
                let mut m = BTreeMap::new();
                for k in KEYS {
                    m.insert(k.to_string(), get(k)?);
                }
                saved::store(SAVE, &m);
                m
            }
        };
        Ok(Gnome {
            original,
            target: None,
            owned: false,
        })
    }

    fn take_over(&mut self) -> Result<(), String> {
        set("night-light-schedule-automatic", "false")?;
        set("night-light-schedule-from", "0.0")?;
        set("night-light-schedule-to", "0.0")?;
        self.owned = true;
        Ok(())
    }

    fn write(&mut self) -> Result<(), String> {
        match self.target {
            None => set("night-light-enabled", "false"),
            Some(k) => {
                if !self.owned {
                    self.take_over()?;
                }
                set("night-light-temperature", &format!("uint32 {k}"))?;
                set("night-light-enabled", "true")
            }
        }
    }
}

impl Backend for Gnome {
    fn name(&self) -> String {
        "GNOME Night Light".into()
    }

    fn apply(&mut self, kelvin: f64, force: bool) -> Result<(), String> {
        let want = if kelvin >= 6450.0 {
            None
        } else {
            Some(kelvin.round().max(1700.0) as u32)
        };
        let changed = match (self.target, want) {
            (Some(a), Some(b)) => a.abs_diff(b) >= 20,
            (a, b) => a != b,
        };
        if !changed && !force {
            return Ok(());
        }
        self.target = want;
        self.write()
    }

    fn watchdog(&mut self) -> Result<bool, String> {
        let enabled = get("night-light-enabled")? == "true";
        let ok = match self.target {
            None => !enabled,
            Some(k) => {
                enabled
                    && parse_u32(&get("night-light-temperature")?)
                        .map(|t| t.abs_diff(k) < 20)
                        .unwrap_or(false)
                    && get("night-light-schedule-automatic")? == "false"
            }
        };
        if ok {
            return Ok(false);
        }
        self.owned = false;
        self.write()?;
        Ok(true)
    }

    fn restore(&mut self) {
        for k in KEYS.iter().rev() {
            if let Some(v) = self.original.get(*k) {
                let _ = set(k, v);
            }
        }
        saved::clear(SAVE);
    }

    fn can_animate(&self) -> bool {
        false // GNOME fades by itself
    }
}
