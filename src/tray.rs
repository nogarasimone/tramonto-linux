// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Simone Nogara (Intarmour®)
//! Tray icon and menu (StatusNotifierItem over D-Bus: KDE, GNOME with the AppIndicator
//! extension — default on Ubuntu — Cinnamon, Xfce, MATE, Budgie, waybar…).

use std::sync::mpsc::Sender;

use ksni::menu::{CheckmarkItem, RadioGroup, RadioItem, StandardItem, SubMenu};
use ksni::{Icon, MenuItem, ToolTip};

use crate::config::{fmt_hhmm, parse_hhmm};
use crate::engine::{Cmd, Msg, Snapshot};
use crate::i18n::{tr, trf};

pub struct Tray {
    pub snap: Snapshot,
    pub tx: Sender<Msg>,
}

const EVENING: [f64; 5] = [4200.0, 3700.0, 3400.0, 3000.0, 2700.0];
const LATE: [f64; 4] = [2700.0, 2300.0, 1900.0, 1500.0];
const TRANSITIONS: [f64; 4] = [20.0, 40.0, 60.0, 90.0];

impl Tray {
    fn send(&self, c: Cmd) {
        let _ = self.tx.send(Msg::Cmd(c, None));
    }
}

fn nearest(values: &[f64], v: f64) -> usize {
    values
        .iter()
        .enumerate()
        .min_by(|a, b| (a.1 - v).abs().total_cmp(&(b.1 - v).abs()))
        .map(|(i, _)| i)
        .unwrap_or(0)
}

fn open(target: &str) {
    let _ = std::process::Command::new("xdg-open")
        .arg(target)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

/// Brand mark drawn in code: half sun, long horizon, short reflection (4x supersampled).
pub fn icon(size: i32, active: bool) -> Icon {
    let (r, g, b) = if active {
        (0xE8u8, 0x79u8, 0x42u8)
    } else {
        (0x75u8, 0x68u8, 0x5F)
    };
    let s = size as f64;
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let mut hits = 0;
            for sy in 0..4 {
                for sx in 0..4 {
                    let px = (x as f64 + (sx as f64 + 0.5) / 4.0) / s;
                    let py = (y as f64 + (sy as f64 + 0.5) / 4.0) / s;
                    // Brand mark geometry (viewBox 164 x 129.5), centred in a square.
                    let (mx, my) = (px * 172.0 - 4.0, py * 172.0 - 21.25);
                    let sun =
                        my <= 60.0 && ((mx - 82.0).powi(2) + (my - 60.0).powi(2)).sqrt() <= 60.0;
                    let pill = |x0: f64, x1: f64, y0: f64| {
                        let (r, cy) = (9.375, y0 + 9.375);
                        let cx = mx.clamp(x0 + r, x1 - r);
                        (mx - cx).powi(2) + (my - cy).powi(2) <= r * r
                    };
                    let horizon = pill(0.0, 164.0, 76.0);
                    let reflection = pill(44.25, 119.75, 110.75);
                    if sun || horizon || reflection {
                        hits += 1;
                    }
                }
            }
            let a = (hits * 255 / 16) as u8;
            data.extend_from_slice(&[a, r, g, b]);
        }
    }
    Icon {
        width: size,
        height: size,
        data,
    }
}

impl ksni::Tray for Tray {
    fn id(&self) -> String {
        "tramonto".into()
    }

    fn title(&self) -> String {
        "Tramonto™".into()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        let on = self.snap.enabled && !self.snap.paused;
        vec![icon(22, on), icon(32, on), icon(48, on)]
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: "Tramonto™".into(),
            description: format!("{} · {:.0} K", self.snap.status, self.snap.kelvin),
            ..Default::default()
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        self.send(Cmd::Toggle);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let s = &self.snap;
        let mut items: Vec<MenuItem<Self>> = Vec::new();
        let mut header = format!("{} · {:.0} K", s.status, s.kelvin);
        if s.offset != 0.0 {
            header.push_str(&format!(" ({:+.0})", s.offset));
        }
        items.push(
            StandardItem {
                label: header,
                enabled: false,
                ..Default::default()
            }
            .into(),
        );
        if let Some(e) = &s.error {
            items.push(
                StandardItem {
                    label: trf("Not working: {}", &[e]),
                    enabled: false,
                    ..Default::default()
                }
                .into(),
            );
        }
        items.push(MenuItem::Separator);

        items.push(
            CheckmarkItem {
                label: tr("Active"),
                checked: s.enabled,
                activate: Box::new(|t: &mut Self| {
                    let on = !t.snap.enabled;
                    t.send(Cmd::SetEnabled(on));
                }),
                ..Default::default()
            }
            .into(),
        );
        let mut pause: Vec<MenuItem<Self>> = vec![
            StandardItem {
                label: tr("For 1 hour"),
                activate: Box::new(|t: &mut Self| t.send(Cmd::Pause(3600))),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: tr("Until sunrise"),
                activate: Box::new(|t: &mut Self| t.send(Cmd::PauseUntilSunrise)),
                ..Default::default()
            }
            .into(),
        ];
        if s.paused {
            pause.push(
                StandardItem {
                    label: tr("Resume"),
                    activate: Box::new(|t: &mut Self| t.send(Cmd::Resume)),
                    ..Default::default()
                }
                .into(),
            );
        }
        items.push(
            SubMenu {
                label: tr("Pause"),
                submenu: pause,
                enabled: s.enabled,
                ..Default::default()
            }
            .into(),
        );
        items.push(MenuItem::Separator);

        items.push(
            StandardItem {
                label: tr("Warmer"),
                icon_name: "go-down".into(),
                activate: Box::new(|t: &mut Self| t.send(Cmd::Nudge(-300.0))),
                ..Default::default()
            }
            .into(),
        );
        items.push(
            StandardItem {
                label: tr("Cooler"),
                icon_name: "go-up".into(),
                activate: Box::new(|t: &mut Self| t.send(Cmd::Nudge(300.0))),
                ..Default::default()
            }
            .into(),
        );
        if s.offset != 0.0 {
            items.push(
                StandardItem {
                    label: tr("Reset adjustment"),
                    activate: Box::new(|t: &mut Self| t.send(Cmd::ResetOffset)),
                    ..Default::default()
                }
                .into(),
            );
        }
        items.push(MenuItem::Separator);

        // Evening temperature
        items.push(
            SubMenu {
                label: format!("{} · {:.0} K", tr("Evening"), s.cfg.evening_k),
                submenu: vec![RadioGroup {
                    selected: nearest(&EVENING, s.cfg.evening_k),
                    select: Box::new(|t: &mut Self, i| t.send(Cmd::SetEveningK(EVENING[i]))),
                    options: EVENING
                        .iter()
                        .map(|k| RadioItem {
                            label: format!("{k:.0} K"),
                            ..Default::default()
                        })
                        .collect(),
                }
                .into()],
                ..Default::default()
            }
            .into(),
        );
        // Late night
        let bed = fmt_hhmm(parse_hhmm(&s.cfg.bedtime).unwrap_or(23 * 60));
        let late_label = if s.cfg.late_enabled {
            format!(
                "{} · {:.0} K",
                trf("Late night from {}", &[&bed]),
                s.cfg.late_k
            )
        } else {
            tr("Late night off")
        };
        let mut late_opts: Vec<RadioItem> = LATE
            .iter()
            .map(|k| RadioItem {
                label: format!("{k:.0} K"),
                ..Default::default()
            })
            .collect();
        late_opts.push(RadioItem {
            label: tr("Off"),
            ..Default::default()
        });
        items.push(
            SubMenu {
                label: late_label,
                submenu: vec![RadioGroup {
                    selected: if s.cfg.late_enabled {
                        nearest(&LATE, s.cfg.late_k)
                    } else {
                        LATE.len()
                    },
                    select: Box::new(|t: &mut Self, i| t.send(Cmd::SetLateK(LATE.get(i).copied()))),
                    options: late_opts,
                }
                .into()],
                ..Default::default()
            }
            .into(),
        );
        // Schedule
        let wake = fmt_hhmm(parse_hhmm(&s.cfg.wake).unwrap_or(420));
        let night = fmt_hhmm(parse_hhmm(&s.cfg.night).unwrap_or(1170));
        items.push(
            SubMenu {
                label: tr("Schedule"),
                submenu: vec![
                    RadioGroup {
                        selected: if s.cfg.use_solar { 0 } else { 1 },
                        select: Box::new(|t: &mut Self, i| t.send(Cmd::SetSolar(i == 0))),
                        options: vec![
                            RadioItem {
                                label: trf("Sunrise and sunset ({})", &[&s.place]),
                                ..Default::default()
                            },
                            RadioItem {
                                label: trf("Fixed times ({}–{})", &[&wake, &night]),
                                ..Default::default()
                            },
                        ],
                    }
                    .into(),
                    MenuItem::Separator,
                    StandardItem {
                        label: s.sun_today.clone(),
                        enabled: false,
                        ..Default::default()
                    }
                    .into(),
                    MenuItem::Separator,
                    SubMenu {
                        label: tr("Transition length"),
                        submenu: vec![RadioGroup {
                            selected: nearest(&TRANSITIONS, s.cfg.transition_minutes),
                            select: Box::new(|t: &mut Self, i| {
                                t.send(Cmd::SetTransition(TRANSITIONS[i]))
                            }),
                            options: TRANSITIONS
                                .iter()
                                .map(|m| RadioItem {
                                    label: trf("{} min", &[&format!("{m:.0}")]),
                                    ..Default::default()
                                })
                                .collect(),
                        }
                        .into()],
                        ..Default::default()
                    }
                    .into(),
                ],
                ..Default::default()
            }
            .into(),
        );
        items.push(MenuItem::Separator);
        items.push(
            CheckmarkItem {
                label: tr("Start at login"),
                checked: s.autostart,
                activate: Box::new(|t: &mut Self| {
                    let on = !t.snap.autostart;
                    t.snap.autostart = on;
                    t.send(Cmd::SetAutostart(on));
                }),
                ..Default::default()
            }
            .into(),
        );
        items.push(
            StandardItem {
                label: tr("Edit settings…"),
                activate: Box::new(|_| {
                    let p = crate::config::path();
                    if !p.exists() {
                        let _ = crate::config::Config::load().save();
                    }
                    open(&p.to_string_lossy());
                }),
                ..Default::default()
            }
            .into(),
        );
        if !s.backend.is_empty() {
            items.push(
                StandardItem {
                    label: trf("Colour control: {}", &[&s.backend]),
                    enabled: false,
                    ..Default::default()
                }
                .into(),
            );
        }
        items.push(
            StandardItem {
                label: tr("About Tramonto™"),
                activate: Box::new(|_| {
                    open("https://get-tramonto.app/?utm_source=app&utm_medium=linux")
                }),
                ..Default::default()
            }
            .into(),
        );
        items.push(MenuItem::Separator);
        items.push(
            StandardItem {
                label: tr("Quit Tramonto™"),
                icon_name: "application-exit".into(),
                activate: Box::new(|t: &mut Self| t.send(Cmd::Quit)),
                ..Default::default()
            }
            .into(),
        );
        items
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn icon_is_drawn() {
        let i = super::icon(22, true);
        assert_eq!(i.data.len(), 22 * 22 * 4);
        let opaque = i.data.chunks(4).filter(|p| p[0] > 200).count();
        assert!(opaque > 80 && opaque < 300, "{opaque}");
        if std::env::var_os("SHOW_ICON").is_some() {
            for row in i.data.chunks(22 * 4) {
                println!(
                    "{}",
                    row.chunks(4)
                        .map(|p| if p[0] > 160 {
                            '#'
                        } else if p[0] > 40 {
                            '+'
                        } else {
                            '.'
                        })
                        .collect::<String>()
                );
            }
        }
    }
}
