// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Simone Nogara (Intarmour®)
//! Any X11 desktop (Cinnamon, MATE, Xfce, LXQt, i3…): gamma ramps per CRTC via XRandR,
//! the same technique as on macOS: every monitor, including external ones.

use std::collections::HashMap;

use x11rb::connection::Connection;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::xproto::Window;
use x11rb::rust_connection::RustConnection;

use super::Backend;
use crate::color::{multipliers, ramp, Rgb};

pub struct X11 {
    conn: RustConnection,
    root: Window,
    mult: Option<Rgb>,
    /// CRTC -> ramp size we wrote.
    written: HashMap<u32, usize>,
    /// CRTC -> the ramps found before Tramonto touched it (keeps calibration from colord etc.).
    baseline: HashMap<u32, [Vec<u16>; 3]>,
}

fn linear(size: usize) -> [Vec<u16>; 3] {
    [ramp(size, 1.0), ramp(size, 1.0), ramp(size, 1.0)]
}

fn scaled(base: &[u16], m: f64) -> Vec<u16> {
    base.iter()
        .map(|v| (*v as f64 * m).round().clamp(0.0, 65535.0) as u16)
        .collect()
}

fn e<E: std::fmt::Display>(err: E) -> String {
    format!("X11: {err}")
}

impl X11 {
    pub fn new() -> Result<X11, String> {
        let (conn, screen) = x11rb::connect(None).map_err(e)?;
        let root = conn.setup().roots[screen].root;
        let v = conn
            .randr_query_version(1, 3)
            .map_err(e)?
            .reply()
            .map_err(e)?;
        if v.major_version < 1 || (v.major_version == 1 && v.minor_version < 2) {
            return Err("X11: RandR 1.2 or later is needed".into());
        }
        let x = X11 {
            conn,
            root,
            mult: None,
            written: HashMap::new(),
            baseline: HashMap::new(),
        };
        if x.crtcs()?.is_empty() {
            return Err("X11: no displays with gamma support (running under XWayland?)".into());
        }
        Ok(x)
    }

    fn crtcs(&self) -> Result<Vec<(u32, usize)>, String> {
        let res = self
            .conn
            .randr_get_screen_resources_current(self.root)
            .map_err(e)?
            .reply()
            .map_err(e)?;
        let mut out = Vec::new();
        for c in res.crtcs {
            let size = self
                .conn
                .randr_get_crtc_gamma_size(c)
                .map_err(e)?
                .reply()
                .map_err(e)?
                .size as usize;
            if size > 1 {
                out.push((c, size));
            }
        }
        Ok(out)
    }

    fn base(&mut self, c: u32, size: usize) -> Result<[Vec<u16>; 3], String> {
        if let Some(b) = self.baseline.get(&c).filter(|b| b[0].len() == size) {
            return Ok(b.clone());
        }
        let g = self
            .conn
            .randr_get_crtc_gamma(c)
            .map_err(e)?
            .reply()
            .map_err(e)?;
        // A tinted curve here means a previous run did not exit cleanly: start from linear.
        let top = |v: &Vec<u16>| v.last().copied().unwrap_or(0) as f64;
        let b = if g.red.len() != size || top(&g.red) < 1000.0 || top(&g.blue) < 0.97 * top(&g.red)
        {
            linear(size)
        } else {
            [g.red, g.green, g.blue]
        };
        self.baseline.insert(c, b.clone());
        Ok(b)
    }

    fn expected(&mut self, c: u32, size: usize, m: Rgb) -> Result<[Vec<u16>; 3], String> {
        let b = self.base(c, size)?;
        Ok([scaled(&b[0], m.r), scaled(&b[1], m.g), scaled(&b[2], m.b)])
    }

    fn write_all(&mut self) -> Result<(), String> {
        let m = self.mult.unwrap_or(Rgb::WHITE);
        self.written.clear();
        for (c, size) in self.crtcs()? {
            let [r, g, b] = self.expected(c, size, m)?;
            self.conn.randr_set_crtc_gamma(c, &r, &g, &b).map_err(e)?;
            self.written.insert(c, size);
        }
        self.conn.flush().map_err(e)?;
        Ok(())
    }
}

impl Backend for X11 {
    fn name(&self) -> String {
        "X11 (RandR gamma)".into()
    }

    fn apply(&mut self, kelvin: f64, force: bool) -> Result<(), String> {
        let m = multipliers(kelvin);
        if !force && self.mult == Some(m) {
            return Ok(());
        }
        self.mult = Some(m);
        self.write_all()
    }

    fn watchdog(&mut self) -> Result<bool, String> {
        let Some(m) = self.mult else { return Ok(false) };
        let crtcs = self.crtcs()?;
        let mut dirty = crtcs.len() != self.written.len();
        if !dirty {
            for (c, size) in &crtcs {
                if self.written.get(c) != Some(size) {
                    dirty = true;
                    break;
                }
                let g = self
                    .conn
                    .randr_get_crtc_gamma(*c)
                    .map_err(e)?
                    .reply()
                    .map_err(e)?;
                let [r, gr, b] = self.expected(*c, *size, m)?;
                let tol = |a: &[u16], b: &[u16]| {
                    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.abs_diff(*y) <= 257)
                };
                if !tol(&g.red, &r) || !tol(&g.green, &gr) || !tol(&g.blue, &b) {
                    dirty = true;
                    break;
                }
            }
        }
        if dirty {
            self.write_all()?;
        }
        Ok(dirty)
    }

    fn restore(&mut self) {
        self.mult = Some(Rgb::WHITE);
        let _ = self.write_all();
    }
}
