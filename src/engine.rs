// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Simone Nogara (Intarmour®)
//! Decides the temperature at every moment and hands it to the backend (Engine.swift).

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant, SystemTime};

use chrono::{DateTime, Local};

use crate::backend::{self, Backend};
use crate::color::{interpolate_kelvin, MIN_K, NEUTRAL_K};
use crate::config::{self, Config};
use crate::i18n::{tr, trf};
use crate::location::{self, Place};
use crate::schedule::{Phase, State};

#[derive(Clone, Debug)]
pub enum Cmd {
    Toggle,
    SetEnabled(bool),
    Pause(u64),
    PauseUntilSunrise,
    Resume,
    Nudge(f64),
    ResetOffset,
    SetEveningK(f64),
    /// None = late night off.
    SetLateK(Option<f64>),
    SetSolar(bool),
    SetTransition(f64),
    SetAutostart(bool),
    Status,
    Quit,
}

pub enum Msg {
    Cmd(Cmd, Option<Sender<String>>),
}

/// Everything the tray needs to draw its menu.
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub status: String,
    pub kelvin: f64,
    pub enabled: bool,
    pub paused: bool,
    pub offset: f64,
    pub cfg: Config,
    pub place: String,
    pub sun_today: String,
    pub backend: String,
    pub error: Option<String>,
    pub autostart: bool,
}

pub struct Engine {
    cfg: Config,
    cfg_mtime: Option<SystemTime>,
    place: Place,
    backend: Option<Box<dyn Backend>>,
    error: Option<String>,
    paused_until: Option<DateTime<Local>>,
    manual_offset: f64,
    offset_was_night: Option<bool>,
    current_k: f64,
    state: State,
    status: String,
    anim: Option<(f64, f64, u32)>,
    on_change: Box<dyn Fn(Snapshot) + Send>,
}

const ANIM_STEPS: u32 = 12;

fn mtime() -> Option<SystemTime> {
    std::fs::metadata(config::path())
        .and_then(|m| m.modified())
        .ok()
}

pub fn resolve_place(cfg: &Config) -> Place {
    match (cfg.latitude, cfg.longitude) {
        (Some(latitude), Some(longitude)) => Place {
            latitude,
            longitude,
            name: if cfg.place_name.is_empty() {
                format!("{latitude:.2}, {longitude:.2}")
            } else {
                cfg.place_name.clone()
            },
        },
        _ => location::from_timezone().unwrap_or_else(location::fallback),
    }
}

pub fn time_str(d: &DateTime<Local>) -> String {
    d.format("%H:%M").to_string()
}

impl Engine {
    pub fn new(cfg: Config, on_change: Box<dyn Fn(Snapshot) + Send>) -> Engine {
        let place = resolve_place(&cfg);
        let (backend, error) = match backend::detect(&cfg.backend) {
            Ok(b) => (Some(b), None),
            Err(e) => {
                eprintln!("tramonto: {e}");
                (None, Some(e))
            }
        };
        Engine {
            cfg_mtime: mtime(),
            cfg,
            place,
            backend,
            error,
            paused_until: None,
            manual_offset: 0.0,
            offset_was_night: None,
            current_k: NEUTRAL_K,
            state: State {
                kelvin: NEUTRAL_K,
                nightness: 0.0,
                lateness: 0.0,
                solar_fallback: false,
            },
            status: String::new(),
            anim: None,
            on_change,
        }
    }

    fn params(&self) -> crate::schedule::Params {
        self.cfg.params(self.place.latitude, self.place.longitude)
    }

    pub fn snapshot(&self) -> Snapshot {
        let p = self.params();
        let now = Local::now();
        let (rise, set) = p.sun_times(&Local, now.date_naive());
        Snapshot {
            status: self.status.clone(),
            kelvin: self.current_k,
            enabled: self.cfg.enabled,
            paused: self.paused_until.is_some(),
            offset: self.manual_offset,
            cfg: self.cfg.clone(),
            place: self.place.name.clone(),
            sun_today: trf(
                "Today: sunrise {}, sunset {}",
                &[&time_str(&rise), &time_str(&set)],
            ),
            backend: self.backend.as_ref().map(|b| b.name()).unwrap_or_default(),
            error: self.error.clone(),
            autostart: crate::autostart::enabled(),
        }
    }

    pub fn status_line(&self) -> String {
        let mut s = format!("{} · {:.0} K", self.status, self.current_k);
        if self.manual_offset != 0.0 && self.cfg.enabled && self.paused_until.is_none() {
            s.push_str(&format!(" ({:+.0} K)", self.manual_offset));
        }
        match (&self.backend, &self.error) {
            (Some(b), _) => s.push_str(&format!(" · {}", b.name())),
            (None, Some(e)) => s.push_str(&format!(" · {}", trf("Not working: {}", &[e]))),
            _ => {}
        }
        s
    }

    fn notify(&self) {
        (self.on_change)(self.snapshot());
    }

    fn save(&mut self) {
        if let Err(e) = self.cfg.save() {
            eprintln!("tramonto: cannot save settings: {e}");
        }
        self.cfg_mtime = mtime();
    }

    pub fn update(&mut self, animated: bool, force: bool) {
        let now = Local::now();
        if self.paused_until.is_some_and(|p| p <= now) {
            self.paused_until = None;
        }
        self.state = self.params().state(&now);
        let is_night = self.state.nightness > 0.5;
        if self.offset_was_night.is_some_and(|was| was != is_night) {
            // A manual adjustment lasts until the next day/night change.
            self.manual_offset = 0.0;
            self.offset_was_night = None;
        }

        let mut target = (self.state.kelvin + self.manual_offset).clamp(MIN_K, NEUTRAL_K);
        if !self.cfg.enabled {
            target = NEUTRAL_K;
            self.status = tr("Off");
        } else if let Some(p) = self.paused_until {
            target = NEUTRAL_K;
            self.status = trf("Paused until {}", &[&time_str(&p)]);
        } else {
            self.status = tr(match self.state.phase() {
                Phase::Day => "Day",
                Phase::Transition => "Transition",
                Phase::Evening => "Evening",
                Phase::TowardsLate => "Towards late night",
                Phase::Late => "Late night",
            });
        }
        self.set_kelvin(target, animated, force);
        self.notify();
    }

    fn set_kelvin(&mut self, kelvin: f64, animated: bool, force: bool) {
        let from = self.current_k;
        self.current_k = kelvin;
        self.anim = None;
        let can_animate = self.backend.as_ref().is_some_and(|b| b.can_animate());
        if !animated || !can_animate || (from - kelvin).abs() < 150.0 {
            self.push(kelvin, force);
        } else {
            self.anim = Some((from, kelvin, 0)); // 0.8 s fade, only for big intentional changes
        }
    }

    fn push(&mut self, kelvin: f64, force: bool) {
        if let Some(b) = self.backend.as_mut() {
            match b.apply(kelvin, force) {
                Ok(()) => self.error = None,
                Err(e) => {
                    if self.error.as_deref() != Some(&e) {
                        eprintln!("tramonto: {e}");
                    }
                    self.error = Some(e);
                }
            }
        }
    }

    fn anim_tick(&mut self) {
        let Some((from, to, step)) = self.anim else {
            return;
        };
        let step = step + 1;
        self.push(
            interpolate_kelvin(from, to, step as f64 / ANIM_STEPS as f64),
            false,
        );
        self.anim = (step < ANIM_STEPS).then_some((from, to, step));
    }

    fn watchdog(&mut self) {
        let Some(b) = self.backend.as_mut() else {
            return;
        };
        match b.watchdog() {
            Ok(true) => self.notify(),
            Ok(false) => {}
            Err(e) => {
                eprintln!("tramonto: {e}");
                self.error = Some(e);
                self.notify();
            }
        }
    }

    fn reload_if_changed(&mut self) {
        let m = mtime();
        if m != self.cfg_mtime {
            self.cfg_mtime = m;
            let backend_before = self.cfg.backend.clone();
            self.cfg = Config::load();
            self.place = resolve_place(&self.cfg);
            if self.cfg.backend != backend_before {
                if let Some(mut b) = self.backend.take() {
                    b.restore();
                }
                match backend::detect(&self.cfg.backend) {
                    Ok(b) => {
                        self.backend = Some(b);
                        self.error = None;
                    }
                    Err(e) => self.error = Some(e),
                }
            }
            self.update(true, true);
        }
    }

    /// Returns a reply for the CLI, and false when it is time to quit.
    pub fn handle(&mut self, cmd: Cmd) -> (String, bool) {
        match cmd {
            Cmd::Toggle => {
                self.cfg.enabled = !self.cfg.enabled;
                self.save();
            }
            Cmd::SetEnabled(on) => {
                self.cfg.enabled = on;
                if on {
                    self.paused_until = None;
                }
                self.save();
            }
            Cmd::Pause(secs) => {
                self.paused_until = Some(Local::now() + chrono::Duration::seconds(secs as i64))
            }
            Cmd::PauseUntilSunrise => {
                self.paused_until = Some(self.params().next_sunrise(&Local::now()))
            }
            Cmd::Resume => self.paused_until = None,
            Cmd::Nudge(k) => {
                self.manual_offset += k;
                self.offset_was_night = Some(self.state.nightness > 0.5);
                self.paused_until = None;
                if !self.cfg.enabled {
                    self.cfg.enabled = true;
                    self.save();
                }
            }
            Cmd::ResetOffset => {
                self.manual_offset = 0.0;
                self.offset_was_night = None;
            }
            Cmd::SetEveningK(k) => {
                self.cfg.evening_k = k;
                self.save();
            }
            Cmd::SetLateK(k) => {
                match k {
                    Some(k) => {
                        self.cfg.late_enabled = true;
                        self.cfg.late_k = k;
                    }
                    None => self.cfg.late_enabled = false,
                }
                self.save();
            }
            Cmd::SetSolar(on) => {
                self.cfg.use_solar = on;
                self.save();
            }
            Cmd::SetTransition(m) => {
                self.cfg.transition_minutes = m;
                self.save();
            }
            Cmd::SetAutostart(on) => {
                if let Err(e) = crate::autostart::set(on) {
                    eprintln!("tramonto: autostart: {e}");
                }
                self.notify();
                return (self.status_line(), true);
            }
            Cmd::Status => return (self.status_line(), true),
            Cmd::Quit => return ("bye".into(), false),
        }
        self.update(true, false);
        (self.status_line(), true)
    }

    pub fn run(mut self, rx: Receiver<Msg>) {
        self.update(false, true);
        let schedule_every = Duration::from_secs(30);
        let watchdog_every = Duration::from_secs(
            self.backend
                .as_ref()
                .map(|b| b.watchdog_interval())
                .unwrap_or(3),
        );
        let reload_every = Duration::from_secs(2);
        let anim_every = Duration::from_millis(800 / ANIM_STEPS as u64);
        let (mut next_sched, mut next_wd, mut next_reload) = (
            Instant::now() + schedule_every,
            Instant::now() + watchdog_every,
            Instant::now() + reload_every,
        );
        let mut last_wall = SystemTime::now();

        loop {
            let now = Instant::now();
            let mut wake = next_sched.min(next_wd).min(next_reload);
            if self.anim.is_some() {
                wake = wake.min(now + anim_every);
            }
            match rx.recv_timeout(wake.saturating_duration_since(now)) {
                Ok(Msg::Cmd(cmd, reply)) => {
                    let (text, keep_going) = self.handle(cmd);
                    if let Some(r) = reply {
                        let _ = r.send(text);
                    }
                    if !keep_going {
                        break;
                    }
                }
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {}
            }
            let now = Instant::now();
            if self.anim.is_some() {
                self.anim_tick();
            }
            // A jump of the wall clock means suspend/resume: re-apply everything.
            let wall = SystemTime::now();
            let jumped = wall
                .duration_since(last_wall)
                .map(|d| d > Duration::from_secs(90))
                .unwrap_or(true);
            last_wall = wall;
            if jumped {
                self.update(false, true);
                next_sched = now + schedule_every;
            }
            if now >= next_sched {
                self.update(false, false);
                next_sched = now + schedule_every;
            }
            if now >= next_wd {
                self.watchdog();
                next_wd = now + watchdog_every;
            }
            if now >= next_reload {
                self.reload_if_changed();
                next_reload = now + reload_every;
            }
        }
        if let Some(mut b) = self.backend.take() {
            b.restore();
        }
    }
}
