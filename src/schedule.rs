// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Simone Nogara (Intarmour®)
//! Day/evening/late-night schedule, ported from Schedule.swift.

use chrono::{DateTime, Datelike, Duration, NaiveDate, Offset, TimeZone};

use crate::color::interpolate_kelvin;
use crate::solar;

#[derive(Clone, Debug)]
pub struct Params {
    pub day_k: f64,
    pub evening_k: f64,
    pub late_enabled: bool,
    pub late_k: f64,
    /// Minutes after midnight; before 12:00 counts as "next night".
    pub bedtime_min: u32,
    pub use_solar: bool,
    pub latitude: f64,
    pub longitude: f64,
    pub wake_min: u32,
    pub night_min: u32,
    pub transition_min: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Day,
    Transition,
    Evening,
    TowardsLate,
    Late,
}

#[derive(Clone, Copy, Debug)]
pub struct State {
    pub kelvin: f64,
    /// 0 = full day, 1 = full night
    pub nightness: f64,
    /// 0 = evening, 1 = late night
    pub lateness: f64,
    /// Solar times wanted but not available today (polar day/night): fixed times apply.
    pub solar_fallback: bool,
}

impl State {
    pub fn phase(&self) -> Phase {
        if self.nightness <= 0.001 {
            Phase::Day
        } else if self.nightness < 0.999 {
            Phase::Transition
        } else if self.lateness >= 0.999 {
            Phase::Late
        } else if self.lateness > 0.001 {
            Phase::TowardsLate
        } else {
            Phase::Evening
        }
    }
}

fn at_minutes<Tz: TimeZone>(tz: &Tz, day: NaiveDate, minutes: f64) -> DateTime<Tz> {
    let midnight = day.and_hms_opt(0, 0, 0).unwrap();
    let start = tz
        .from_local_datetime(&midnight)
        .earliest()
        .unwrap_or_else(|| tz.from_utc_datetime(&midnight));
    start + Duration::milliseconds((minutes * 60_000.0).round() as i64)
}

fn noon_offset_hours<Tz: TimeZone>(tz: &Tz, day: NaiveDate) -> f64 {
    let noon = day.and_hms_opt(12, 0, 0).unwrap();
    let off = match tz.from_local_datetime(&noon).earliest() {
        Some(dt) => dt.offset().fix().local_minus_utc(),
        None => tz.offset_from_utc_datetime(&noon).fix().local_minus_utc(),
    };
    off as f64 / 3600.0
}

impl Params {
    fn solar<Tz: TimeZone>(&self, tz: &Tz, day: NaiveDate) -> Option<(DateTime<Tz>, DateTime<Tz>)> {
        let (r, s) = solar::times(
            day.ordinal(),
            self.latitude,
            self.longitude,
            noon_offset_hours(tz, day),
        )?;
        Some((at_minutes(tz, day, r * 60.0), at_minutes(tz, day, s * 60.0)))
    }

    pub fn sun_times<Tz: TimeZone>(&self, tz: &Tz, day: NaiveDate) -> (DateTime<Tz>, DateTime<Tz>) {
        if self.use_solar {
            if let Some(t) = self.solar(tz, day) {
                return t;
            }
        }
        (
            at_minutes(tz, day, self.wake_min as f64),
            at_minutes(tz, day, self.night_min as f64),
        )
    }

    fn half_transition_secs(&self) -> f64 {
        self.transition_min.max(1.0) * 30.0
    }

    pub fn state<Tz: TimeZone>(&self, now: &DateTime<Tz>) -> State {
        let tz = now.timezone();
        let half = self.half_transition_secs();
        let ramp = |x: &DateTime<Tz>, center: &DateTime<Tz>| -> f64 {
            let d = (x.clone() - center.clone()).num_milliseconds() as f64 / 1000.0;
            ((d + half) / (2.0 * half)).clamp(0.0, 1.0)
        };
        let today = now.date_naive();

        // Day between sunrise and sunset; yesterday and tomorrow too, because yesterday's
        // sunset can fall after today's midnight (and tomorrow's sunrise before).
        let mut dayness: f64 = 0.0;
        for off in [-1i64, 0, 1] {
            let d = today + Duration::days(off);
            let (rise, set) = self.sun_times(&tz, d);
            dayness = dayness.max(ramp(now, &rise).min(1.0 - ramp(now, &set)));
        }
        let nightness = 1.0 - dayness;

        // Late night: 30-minute ramp up to bedtime, lasting until the next sunrise.
        let mut lateness: f64 = 0.0;
        if self.late_enabled {
            for off in [-1i64, 0] {
                let d = today + Duration::days(off);
                let bed_day = if self.bedtime_min < 12 * 60 {
                    d + Duration::days(1)
                } else {
                    d
                };
                let bed = at_minutes(&tz, bed_day, self.bedtime_min as f64);
                let ramp_start = bed - Duration::minutes(30);
                let morning = self.sun_times(&tz, d + Duration::days(1)).0
                    + Duration::milliseconds((half * 1000.0) as i64);
                if *now >= ramp_start && *now < morning {
                    let secs = (now.clone() - ramp_start).num_milliseconds() as f64 / 1000.0;
                    lateness = lateness.max((secs / 1800.0).min(1.0));
                }
            }
        }

        let night = interpolate_kelvin(self.evening_k, self.late_k, lateness);
        let kelvin = interpolate_kelvin(self.day_k, night, nightness);
        State {
            kelvin,
            nightness,
            lateness,
            solar_fallback: self.use_solar && self.solar(&tz, today).is_none(),
        }
    }

    pub fn next_sunrise<Tz: TimeZone>(&self, now: &DateTime<Tz>) -> DateTime<Tz> {
        let tz = now.timezone();
        let today = now.date_naive();
        let r = self.sun_times(&tz, today).0;
        if r > *now {
            return r;
        }
        self.sun_times(&tz, today + Duration::days(1)).0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::FixedOffset;

    fn params() -> Params {
        Params {
            day_k: 6500.0,
            evening_k: 3400.0,
            late_enabled: true,
            late_k: 2700.0,
            bedtime_min: 23 * 60,
            use_solar: false,
            latitude: 45.81,
            longitude: 9.09,
            wake_min: 7 * 60,
            night_min: 19 * 60 + 30,
            transition_min: 60.0,
        }
    }

    fn at(h: u32, m: u32) -> DateTime<FixedOffset> {
        let tz = FixedOffset::east_opt(3600).unwrap();
        tz.with_ymd_and_hms(2026, 12, 12, h, m, 0).unwrap()
    }

    #[test]
    fn fixed_schedule_phases() {
        let p = params();
        let noon = p.state(&at(12, 0));
        assert_eq!(noon.phase(), Phase::Day);
        assert!((noon.kelvin - 6500.0).abs() < 1.0);

        let mid = p.state(&at(19, 30));
        assert_eq!(mid.phase(), Phase::Transition);
        assert!((mid.nightness - 0.5).abs() < 0.01);

        let eve = p.state(&at(21, 0));
        assert_eq!(eve.phase(), Phase::Evening);
        assert!((eve.kelvin - 3400.0).abs() < 1.0);

        let late = p.state(&at(23, 30));
        assert_eq!(late.phase(), Phase::Late);
        assert!((late.kelvin - 2700.0).abs() < 1.0);

        let night = p.state(&at(3, 0));
        assert_eq!(night.phase(), Phase::Late, "late night lasts until sunrise");

        let morning = p.state(&at(8, 0));
        assert_eq!(morning.phase(), Phase::Day);
    }

    #[test]
    fn late_disabled_stays_evening() {
        let mut p = params();
        p.late_enabled = false;
        let s = p.state(&at(23, 30));
        assert_eq!(s.phase(), Phase::Evening);
        assert!((s.kelvin - 3400.0).abs() < 1.0);
    }

    #[test]
    fn solar_schedule_in_december() {
        let mut p = params();
        p.use_solar = true;
        assert_eq!(p.state(&at(12, 0)).phase(), Phase::Day);
        assert_eq!(p.state(&at(18, 30)).phase(), Phase::Evening);
        assert!(!p.state(&at(12, 0)).solar_fallback);
        let next = p.next_sunrise(&at(22, 0));
        assert_eq!(
            next.date_naive(),
            NaiveDate::from_ymd_opt(2026, 12, 13).unwrap()
        );
    }

    #[test]
    fn polar_night_falls_back_to_fixed_times() {
        let mut p = params();
        p.use_solar = true;
        p.latitude = 78.2;
        p.longitude = 15.6;
        let s = p.state(&at(12, 0));
        assert!(s.solar_fallback);
        assert_eq!(s.phase(), Phase::Day);
    }
}
