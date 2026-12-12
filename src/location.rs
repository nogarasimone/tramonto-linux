// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Simone Nogara (Intarmour®)
//! Location guessed from the system time zone (no network, no permissions):
//! the coordinates of the zone's main city in tzdata's zone1970.tab / zone.tab.

pub struct Place {
    pub latitude: f64,
    pub longitude: f64,
    pub name: String,
}

/// Como, Italy: same default as the macOS app.
pub fn fallback() -> Place {
    Place {
        latitude: 45.81,
        longitude: 9.09,
        name: "Como".into(),
    }
}

pub fn system_zone() -> Option<String> {
    if let Ok(tz) = std::env::var("TZ") {
        let tz = tz.trim_start_matches(':');
        if tz.contains('/') && !tz.starts_with('/') {
            return Some(tz.to_string());
        }
    }
    if let Ok(target) = std::fs::read_link("/etc/localtime") {
        let s = target.to_string_lossy().to_string();
        if let Some(i) = s.find("zoneinfo/") {
            return Some(
                s[i + 9..]
                    .trim_start_matches("posix/")
                    .trim_start_matches("right/")
                    .to_string(),
            );
        }
    }
    std::fs::read_to_string("/etc/timezone")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// ISO 6709 "+DDMM[SS]" / "+DDDMM[SS]" pair, as in zone.tab.
fn parse_iso6709(s: &str) -> Option<(f64, f64)> {
    let split = s[1..].find(['+', '-'])? + 1;
    let (lat, lon) = s.split_at(split);
    Some((parse_coord(lat, 2)?, parse_coord(lon, 3)?))
}

fn parse_coord(s: &str, deg_digits: usize) -> Option<f64> {
    let sign = match s.chars().next()? {
        '+' => 1.0,
        '-' => -1.0,
        _ => return None,
    };
    let d = &s[1..];
    if d.len() < deg_digits + 2 || !d.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let deg: f64 = d[..deg_digits].parse().ok()?;
    let min: f64 = d[deg_digits..deg_digits + 2].parse().ok()?;
    let sec: f64 = if d.len() >= deg_digits + 4 {
        d[deg_digits + 2..deg_digits + 4].parse().ok()?
    } else {
        0.0
    };
    Some(sign * (deg + min / 60.0 + sec / 3600.0))
}

pub fn lookup(zone: &str, table: &str) -> Option<(f64, f64)> {
    table.lines().filter(|l| !l.starts_with('#')).find_map(|l| {
        let mut cols = l.split('\t');
        let _cc = cols.next()?;
        let coords = cols.next()?;
        (cols.next()? == zone)
            .then(|| parse_iso6709(coords))
            .flatten()
    })
}

pub fn from_timezone() -> Option<Place> {
    let zone = system_zone()?;
    for f in [
        "/usr/share/zoneinfo/zone1970.tab",
        "/usr/share/zoneinfo/zone.tab",
    ] {
        if let Ok(t) = std::fs::read_to_string(f) {
            if let Some((lat, lon)) = lookup(&zone, &t) {
                let name = zone.rsplit('/').next().unwrap_or(&zone).replace('_', " ");
                return Some(Place {
                    latitude: lat,
                    longitude: lon,
                    name,
                });
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const TAB: &str =
        "# comment\nIT,SM,VA\t+4154+01229\tEurope/Rome\nUS\t+404251-0740023\tAmerica/New_York\n";

    #[test]
    fn parses_zone_tab() {
        let (lat, lon) = lookup("Europe/Rome", TAB).unwrap();
        assert!((lat - 41.9).abs() < 0.01 && (lon - 12.483).abs() < 0.01);
        let (lat, lon) = lookup("America/New_York", TAB).unwrap();
        assert!((lat - 40.714).abs() < 0.01 && (lon + 74.006).abs() < 0.01);
        assert!(lookup("Mars/Base", TAB).is_none());
    }
}
