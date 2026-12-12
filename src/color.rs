// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Simone Nogara (Intarmour®)
//! Colour maths, ported from the macOS app (ColorMath.swift).

/// Per-channel multipliers (0..=1) applied to the display gamma curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgb {
    pub r: f64,
    pub g: f64,
    pub b: f64,
}

impl Rgb {
    pub const WHITE: Rgb = Rgb {
        r: 1.0,
        g: 1.0,
        b: 1.0,
    };
}

pub const NEUTRAL_K: f64 = 6500.0;
pub const MIN_K: f64 = 1200.0;

/// Black-body approximation (Tanner Helland), values 0..=1.
pub fn raw_rgb(kelvin: f64) -> Rgb {
    let t = kelvin.clamp(1000.0, 40000.0) / 100.0;
    let (r, g) = if t <= 66.0 {
        (255.0, 99.4708025861 * t.ln() - 161.1195681661)
    } else {
        (
            329.698727446 * (t - 60.0).powf(-0.1332047592),
            288.1221695283 * (t - 60.0).powf(-0.0755148492),
        )
    };
    let b = if t >= 66.0 {
        255.0
    } else if t <= 19.0 {
        0.0
    } else {
        138.5177312231 * (t - 10.0).ln() - 305.0447927307
    };
    let c = |v: f64| v.clamp(0.0, 255.0) / 255.0;
    Rgb {
        r: c(r),
        g: c(g),
        b: c(b),
    }
}

/// Normalised multipliers: 6500 K = no change.
pub fn multipliers(kelvin: f64) -> Rgb {
    if kelvin >= NEUTRAL_K - 1.0 {
        return Rgb::WHITE;
    }
    let reference = raw_rgb(NEUTRAL_K);
    let v = raw_rgb(kelvin);
    Rgb {
        r: (v.r / reference.r).min(1.0),
        g: (v.g / reference.g).min(1.0),
        b: (v.b / reference.b).min(1.0),
    }
}

/// Interpolation in mired (1e6/K): perceptually even transitions.
pub fn interpolate_kelvin(a: f64, b: f64, t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    let ma = 1e6 / a;
    let mb = 1e6 / b;
    1e6 / (ma + (mb - ma) * t)
}

/// A linear gamma ramp of `size` entries scaled by `m` (one channel).
pub fn ramp(size: usize, m: f64) -> Vec<u16> {
    if size == 0 {
        return Vec::new();
    }
    let den = (size.max(2) - 1) as f64;
    (0..size)
        .map(|i| ((i as f64 / den) * m * 65535.0).round().clamp(0.0, 65535.0) as u16)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_is_white() {
        assert_eq!(multipliers(6500.0), Rgb::WHITE);
        assert_eq!(multipliers(9000.0), Rgb::WHITE);
    }

    #[test]
    fn warm_reduces_blue_most() {
        let m = multipliers(3400.0);
        assert!((m.r - 1.0).abs() < 1e-9);
        assert!(m.g < 1.0 && m.b < m.g);
        let late = multipliers(2700.0);
        assert!(late.b < m.b);
    }

    #[test]
    fn interpolation_endpoints() {
        assert!((interpolate_kelvin(6500.0, 3400.0, 0.0) - 6500.0).abs() < 1e-6);
        assert!((interpolate_kelvin(6500.0, 3400.0, 1.0) - 3400.0).abs() < 1e-6);
        let mid = interpolate_kelvin(6500.0, 3400.0, 0.5);
        assert!(
            mid > 3400.0 && mid < 4950.0,
            "mired midpoint is below the linear midpoint"
        );
    }

    #[test]
    fn ramp_shape() {
        let r = ramp(256, 1.0);
        assert_eq!(r[0], 0);
        assert_eq!(r[255], 65535);
        let h = ramp(256, 0.5);
        assert_eq!(h[255], 32768);
        assert!(ramp(0, 1.0).is_empty());
    }
}
