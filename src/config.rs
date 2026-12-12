// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Simone Nogara (Intarmour®)
//! Settings stored in ~/.config/tramonto/config.toml.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::schedule::Params;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Master switch.
    pub enabled: bool,
    pub day_k: f64,
    pub evening_k: f64,
    pub late_enabled: bool,
    pub late_k: f64,
    /// "HH:MM"; before 12:00 counts as the following night.
    pub bedtime: String,
    /// true = sunrise/sunset at your location, false = fixed times below.
    pub use_solar: bool,
    /// Empty = guessed from the system time zone.
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub place_name: String,
    pub wake: String,
    pub night: String,
    pub transition_minutes: f64,
    /// auto | gnome | kde | wlroots | x11
    pub backend: String,
    /// auto | en | it | de | fr | es | pt
    pub language: String,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            enabled: true,
            day_k: 6500.0,
            evening_k: 3400.0,
            late_enabled: true,
            late_k: 2700.0,
            bedtime: "23:00".into(),
            use_solar: true,
            latitude: None,
            longitude: None,
            place_name: String::new(),
            wake: "07:00".into(),
            night: "19:30".into(),
            transition_minutes: 60.0,
            backend: "auto".into(),
            language: "auto".into(),
        }
    }
}

pub fn parse_hhmm(s: &str) -> Option<u32> {
    let (h, m) = s.trim().split_once(':')?;
    let h: u32 = h.parse().ok()?;
    let m: u32 = m.parse().ok()?;
    (h < 24 && m < 60).then_some(h * 60 + m)
}

pub fn fmt_hhmm(min: u32) -> String {
    format!("{:02}:{:02}", (min / 60) % 24, min % 60)
}

pub fn config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home().join(".config"))
        .join("tramonto")
}

pub fn state_dir() -> PathBuf {
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home().join(".local/state"))
        .join("tramonto")
}

pub fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"))
}

pub fn path() -> PathBuf {
    config_dir().join("config.toml")
}

impl Config {
    pub fn load() -> Config {
        match std::fs::read_to_string(path()) {
            Ok(s) => toml::from_str::<Config>(&s).unwrap_or_else(|e| {
                eprintln!("tramonto: {}: {e}; using defaults", path().display());
                Config::default()
            }),
            Err(_) => Config::default(),
        }
        .sanitized()
    }

    pub fn save(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(config_dir())?;
        let body = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        let text = format!(
            "# Tramonto settings. Edit while Tramonto is running: changes apply within a few seconds.\n\
             # Temperatures in kelvin (6500 = neutral). Times as HH:MM.\n\
             # backend: auto | gnome | kde | wlroots | x11\n\n{body}"
        );
        let tmp = path().with_extension("toml.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(tmp, path())
    }

    fn sanitized(mut self) -> Config {
        let k = |v: f64, d: f64| {
            if v.is_finite() {
                v.clamp(1200.0, 6500.0)
            } else {
                d
            }
        };
        self.day_k = k(self.day_k, 6500.0);
        self.evening_k = k(self.evening_k, 3400.0);
        self.late_k = k(self.late_k, 2700.0);
        if !self.transition_minutes.is_finite() {
            self.transition_minutes = 60.0;
        }
        self.transition_minutes = self.transition_minutes.clamp(1.0, 180.0);
        self.latitude = self.latitude.filter(|v| v.is_finite() && v.abs() <= 90.0);
        self.longitude = self.longitude.filter(|v| v.is_finite() && v.abs() <= 180.0);
        self
    }

    pub fn params(&self, lat: f64, lon: f64) -> Params {
        Params {
            day_k: self.day_k,
            evening_k: self.evening_k,
            late_enabled: self.late_enabled,
            late_k: self.late_k,
            bedtime_min: parse_hhmm(&self.bedtime).unwrap_or(23 * 60),
            use_solar: self.use_solar,
            latitude: lat,
            longitude: lon,
            wake_min: parse_hhmm(&self.wake).unwrap_or(7 * 60),
            night_min: parse_hhmm(&self.night).unwrap_or(19 * 60 + 30),
            transition_min: self.transition_minutes,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_parse() {
        assert_eq!(parse_hhmm("23:00"), Some(1380));
        assert_eq!(parse_hhmm(" 7:05 "), Some(425));
        assert_eq!(parse_hhmm("24:00"), None);
        assert_eq!(fmt_hhmm(425), "07:05");
    }

    #[test]
    fn partial_file_keeps_defaults_and_clamps() {
        let c: Config = toml::from_str("evening_k = 900\nlatitude = 120.0").unwrap();
        let c = c.sanitized();
        assert_eq!(c.evening_k, 1200.0);
        assert_eq!(c.late_k, 2700.0);
        assert_eq!(c.latitude, None);
    }

    #[test]
    fn round_trip() {
        let c = Config::default();
        let s = toml::to_string_pretty(&c).unwrap();
        let back: Config = toml::from_str(&s).unwrap();
        assert_eq!(back.bedtime, "23:00");
    }
}
