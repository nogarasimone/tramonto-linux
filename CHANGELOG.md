# Changelog

All notable changes to Tramonto™ for Linux. Dates are YYYY-MM-DD.
The format follows [Keep a Changelog](https://keepachangelog.com/) and versions follow [SemVer](https://semver.org/).

## [Unreleased]

## [0.1.0] - 2026-12-12

First public preview.

### Added
- Warmer screen colours at sunset, a deeper tint late at night (from 23:00 by default) and normal colours by day, with a gentle 60-minute transition.
- Sunrise and sunset computed offline for your location, guessed from the system time zone; coordinates and fixed times can be set in the settings file.
- Works on GNOME and KDE Plasma (X11 and Wayland, through their Night Light), on wlroots compositors such as Sway and Hyprland (Wayland gamma control), and on any X11 desktop such as Cinnamon, MATE and Xfce (per-monitor gamma, external monitors included).
- Tray menu: on/off, pause for an hour or until sunrise, warmer/cooler, evening and late-night temperatures, schedule and transition length, start at login.
- Commands for keyboard shortcuts: `tramonto warmer`, `cooler`, `toggle`, `pause`, `resume`, `status`, plus `tramonto doctor` to check what works on your desktop.
- Colours are checked every few seconds and restored if another program resets them; your own Night Light settings come back when Tramonto quits, even after a crash.
- English, Italian, German, French, Spanish and Portuguese.
