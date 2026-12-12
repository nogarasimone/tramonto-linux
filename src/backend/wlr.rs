// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Simone Nogara (Intarmour®)
//! wlroots-based Wayland compositors (Sway, Hyprland, river, Wayfire, labwc, niri…):
//! the wlr-gamma-control-unstable-v1 protocol. The tint stays as long as our
//! connection is open and is dropped by the compositor when Tramonto exits.

use std::io::{Seek, SeekFrom, Write};
use std::os::fd::{AsFd, FromRawFd, OwnedFd};

use wayland_client::protocol::{wl_output, wl_registry};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle};
use wayland_protocols_wlr::gamma_control::v1::client::{
    zwlr_gamma_control_manager_v1::ZwlrGammaControlManagerV1,
    zwlr_gamma_control_v1::{self, ZwlrGammaControlV1},
};

use super::Backend;
use crate::color::{multipliers, ramp, Rgb};

struct Output {
    global: u32,
    output: wl_output::WlOutput,
    control: Option<ZwlrGammaControlV1>,
    size: Option<usize>,
    failed: bool,
    written: bool,
}

#[derive(Default)]
struct State {
    manager: Option<ZwlrGammaControlManagerV1>,
    outputs: Vec<Output>,
    changed: bool,
}

pub struct Wlr {
    conn: Connection,
    queue: EventQueue<State>,
    state: State,
    mult: Option<Rgb>,
    ticks: u32,
}

fn e<E: std::fmt::Display>(err: E) -> String {
    format!("Wayland: {err}")
}

impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global {
                name,
                interface,
                version,
            } => {
                if interface == ZwlrGammaControlManagerV1::interface().name {
                    state.manager = Some(registry.bind(name, 1, qh, ()));
                } else if interface == wl_output::WlOutput::interface().name {
                    let output = registry.bind(name, version.min(3), qh, ());
                    state.outputs.push(Output {
                        global: name,
                        output,
                        control: None,
                        size: None,
                        failed: false,
                        written: false,
                    });
                    state.changed = true;
                }
            }
            wl_registry::Event::GlobalRemove { name } => {
                state.outputs.retain(|o| {
                    if o.global == name {
                        if let Some(c) = &o.control {
                            c.destroy();
                        }
                        false
                    } else {
                        true
                    }
                });
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_output::WlOutput, ()> for State {
    fn event(
        _: &mut Self,
        _: &wl_output::WlOutput,
        _: wl_output::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwlrGammaControlManagerV1, ()> for State {
    fn event(
        _: &mut Self,
        _: &ZwlrGammaControlManagerV1,
        _: <ZwlrGammaControlManagerV1 as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwlrGammaControlV1, u32> for State {
    fn event(
        state: &mut Self,
        control: &ZwlrGammaControlV1,
        event: zwlr_gamma_control_v1::Event,
        global: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(o) = state.outputs.iter_mut().find(|o| o.global == *global) else {
            return;
        };
        match event {
            zwlr_gamma_control_v1::Event::GammaSize { size } => {
                o.size = Some(size as usize);
                state.changed = true;
            }
            zwlr_gamma_control_v1::Event::Failed => {
                // Another program (gammastep, wlsunset, hyprsunset…) holds the gamma, or the output went away.
                control.destroy();
                o.control = None;
                o.failed = true;
            }
            _ => {}
        }
    }
}

fn memfd(data: &[u8]) -> Result<OwnedFd, String> {
    let name = c"tramonto-gamma";
    let fd = unsafe { libc::memfd_create(name.as_ptr(), libc::MFD_CLOEXEC) };
    if fd < 0 {
        return Err(e(std::io::Error::last_os_error()));
    }
    let owned = unsafe { OwnedFd::from_raw_fd(fd) };
    let mut f = std::fs::File::from(owned);
    f.write_all(data).map_err(e)?;
    f.seek(SeekFrom::Start(0)).map_err(e)?;
    Ok(OwnedFd::from(f))
}

impl Wlr {
    pub fn new() -> Result<Wlr, String> {
        let conn = Connection::connect_to_env().map_err(e)?;
        let mut queue = conn.new_event_queue();
        let qh = queue.handle();
        conn.display().get_registry(&qh, ());
        let mut state = State::default();
        queue.roundtrip(&mut state).map_err(e)?;
        if state.manager.is_none() {
            return Err(
                "Wayland: this compositor does not offer gamma control (wlr-gamma-control)".into(),
            );
        }
        let mut w = Wlr {
            conn,
            queue,
            state,
            mult: None,
            ticks: 0,
        };
        w.ensure_controls()?;
        if !w.state.outputs.is_empty() && w.state.outputs.iter().all(|o| o.failed) {
            return Err("Wayland: the compositor refused gamma control (another program such as gammastep, wlsunset or hyprsunset is using it, or the display does not support it)".into());
        }
        Ok(w)
    }

    fn ensure_controls(&mut self) -> Result<(), String> {
        let qh = self.queue.handle();
        let mut created = false;
        if let Some(manager) = &self.state.manager {
            for o in self
                .state
                .outputs
                .iter_mut()
                .filter(|o| o.control.is_none() && !o.failed)
            {
                o.control = Some(manager.get_gamma_control(&o.output, &qh, o.global));
                o.written = false;
                created = true;
            }
        }
        if created {
            self.queue.roundtrip(&mut self.state).map_err(e)?;
        }
        Ok(())
    }

    fn write_all(&mut self) -> Result<(), String> {
        let m = self.mult.unwrap_or(Rgb::WHITE);
        for o in self.state.outputs.iter_mut() {
            let (Some(c), Some(size)) = (&o.control, o.size) else {
                continue;
            };
            let mut bytes = Vec::with_capacity(size * 6);
            for ch in [m.r, m.g, m.b] {
                for v in ramp(size, ch) {
                    bytes.extend_from_slice(&v.to_ne_bytes());
                }
            }
            let fd = memfd(&bytes)?;
            c.set_gamma(fd.as_fd());
            o.written = true;
        }
        self.conn.flush().map_err(e)?;
        self.state.changed = false;
        Ok(())
    }
}

impl Backend for Wlr {
    fn name(&self) -> String {
        "Wayland (wlr gamma control)".into()
    }

    fn apply(&mut self, kelvin: f64, force: bool) -> Result<(), String> {
        let m = multipliers(kelvin);
        if !force && self.mult == Some(m) {
            return Ok(());
        }
        self.mult = Some(m);
        self.ensure_controls()?;
        self.write_all()
    }

    fn watchdog(&mut self) -> Result<bool, String> {
        self.queue.roundtrip(&mut self.state).map_err(e)?;
        // Every ~30 s, try again on outputs that refused (e.g. gammastep has since quit).
        self.ticks = self.ticks.wrapping_add(1);
        if self.ticks.is_multiple_of(10) {
            for o in self.state.outputs.iter_mut().filter(|o| o.failed) {
                o.failed = false;
            }
        }
        self.ensure_controls()?;
        let pending = self.state.changed
            || self
                .state
                .outputs
                .iter()
                .any(|o| o.size.is_some() && !o.written);
        if pending && self.mult.is_some() {
            self.write_all()?;
            return Ok(true);
        }
        Ok(false)
    }

    fn restore(&mut self) {
        for o in &self.state.outputs {
            if let Some(c) = &o.control {
                c.destroy(); // the compositor restores the original ramps
            }
        }
        let _ = self.conn.flush();
    }
}
