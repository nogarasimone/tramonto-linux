// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Simone Nogara (Intarmour®)
//! Offline sunrise/sunset ("Almanac for Computers"), ported from Solar.swift.

/// Sunrise and sunset for a day, as hours after local midnight (may fall outside 0..24).
/// `day_of_year` starts at 1; `tz_offset_hours` is the UTC offset at local noon.
/// Returns None when the sun never rises or never sets (polar day/night).
pub fn times(
    day_of_year: u32,
    latitude: f64,
    longitude: f64,
    tz_offset_hours: f64,
) -> Option<(f64, f64)> {
    let zenith: f64 = 90.833;
    let rad = |d: f64| d.to_radians();
    let deg = |r: f64| r.to_degrees();
    let norm = |v: f64, m: f64| {
        let x = v % m;
        if x < 0.0 {
            x + m
        } else {
            x
        }
    };
    let day = day_of_year as f64;

    let calc = |rising: bool| -> Option<(f64, f64)> {
        let lng_hour = longitude / 15.0;
        let t = day + ((if rising { 6.0 } else { 18.0 }) - lng_hour) / 24.0;
        let m = 0.9856 * t - 3.289;
        let l = norm(
            m + 1.916 * rad(m).sin() + 0.020 * rad(2.0 * m).sin() + 282.634,
            360.0,
        );
        let mut ra = norm(deg((0.91764 * rad(l).tan()).atan()), 360.0);
        let l_quadrant = (l / 90.0).floor() * 90.0;
        let ra_quadrant = (ra / 90.0).floor() * 90.0;
        ra = (ra + l_quadrant - ra_quadrant) / 15.0;

        let sin_dec = 0.39782 * rad(l).sin();
        let cos_dec = sin_dec.asin().cos();
        let cos_h =
            (rad(zenith).cos() - sin_dec * rad(latitude).sin()) / (cos_dec * rad(latitude).cos());
        if !(-1.0..=1.0).contains(&cos_h) {
            return None;
        }
        let half_day = deg(cos_h.acos()) / 15.0;
        let h = if rising { 24.0 - half_day } else { half_day };
        let local_mean_time = h + ra - 0.06571 * t - 6.622;
        let ut = norm(local_mean_time - lng_hour, 24.0);
        Some((ut + tz_offset_hours, half_day))
    };

    // Anchor to solar noon so that a sunset past midnight (or a sunrise before) lands on the right day.
    let solar_noon = 12.0 - longitude / 15.0 + tz_offset_hours;
    let align = |hour: f64, target: f64| hour + 24.0 * ((target - hour) / 24.0).round();
    let r = calc(true)?;
    let s = calc(false)?;
    let rise = align(r.0, solar_noon - r.1);
    let set = align(s.0, solar_noon + s.1);
    if rise < set {
        Some((rise, set))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn como_summer_solstice() {
        // Como, 21 June (day 172), CEST = UTC+2: sunrise ~05:35, sunset ~21:15.
        let (rise, set) = times(172, 45.81, 9.09, 2.0).unwrap();
        assert!((rise - 5.58).abs() < 0.2, "rise {rise}");
        assert!((set - 21.25).abs() < 0.2, "set {set}");
    }

    #[test]
    fn como_winter() {
        // 12 December (day 346), CET = UTC+1: sunrise ~07:55, sunset ~16:40.
        let (rise, set) = times(346, 45.81, 9.09, 1.0).unwrap();
        assert!((rise - 7.95).abs() < 0.2, "rise {rise}");
        assert!((set - 16.68).abs() < 0.2, "set {set}");
    }

    #[test]
    fn polar_night_is_none() {
        assert!(times(355, 78.2, 15.6, 1.0).is_none()); // Longyearbyen in December
    }

    #[test]
    fn sunset_after_midnight_is_kept_on_same_day() {
        // A zone far east of its longitude: sunset can wrap past 24.
        let (rise, set) = times(172, 64.1, -21.9, 6.0).unwrap();
        assert!(set > 24.0 && rise < set);
    }
}
