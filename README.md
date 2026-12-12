# Tramonto™ for Linux

[![CI](https://github.com/nogarasimone/tramonto-linux/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/nogarasimone/tramonto-linux/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/nogarasimone/tramonto-linux?label=release&color=E87942)](https://github.com/nogarasimone/tramonto-linux/releases/latest)
[![License: GPL v3+](https://img.shields.io/badge/license-GPL--3.0--or--later-BF4D29)](LICENSE)
![Platforms](https://img.shields.io/badge/desktops-GNOME%20%C2%B7%20KDE%20%C2%B7%20Sway%20%C2%B7%20Hyprland%20%C2%B7%20X11-75685F)
[![Website](https://img.shields.io/badge/web-get--tramonto.app-F3B36B)](https://get-tramonto.app)

Tramonto™ by Intarmour® warms the screen at sunset and brings normal colours back at sunrise.
This is the Linux edition of the Mac app (Mac App Store: "Tramonto: Warm Screen"). Website: https://get-tramonto.app

Separate repository on purpose: macOS lives in `get-tramonto`, Windows in `tramonto-windows`.

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/nogarasimone/tramonto-linux/main/install.sh | sh
```

The script picks the `.deb` (Ubuntu, Debian, Mint…), the `.rpm` (Fedora, openSUSE…) or, elsewhere, the AppImage in `~/.local/bin` (no root; force it with `sh -s -- --user`), and checks its SHA-256. Remove with `sh -s -- --uninstall`.
Or download a package from [Releases](https://github.com/nogarasimone/tramonto-linux/releases/latest) or [get-tramonto.app](https://get-tramonto.app/download/). Arch: `packaging/arch/PKGBUILD` (AUR `tramonto-bin`).

Then run `tramonto doctor` to see which colour control your desktop uses.

## How it changes the colours

Linux has no single way to tint the screen, so Tramonto picks a backend per session (`tramonto doctor` shows which):

| Desktop | Session | Backend | Notes |
|---|---|---|---|
| GNOME, Ubuntu, Budgie, Pantheon | X11 + Wayland | GNOME Night Light (gsettings) | Night Light set to "always on", Tramonto moves its temperature; your settings come back on quit |
| KDE Plasma 5/6 | X11 + Wayland | KWin Night Light (kwinrc + D-Bus) | Same idea, "constant" mode |
| Sway, Hyprland, river, Wayfire, labwc, niri | Wayland | wlr-gamma-control | Per monitor; refuses if gammastep/wlsunset/hyprsunset already runs |
| Cinnamon, MATE, Xfce, LXQt, i3, … | X11 | XRandR gamma per CRTC | Per monitor incl. external; keeps colord calibration as baseline |

Mutter (GNOME) and KWin (KDE) do not let other programs set gamma on Wayland, which is why those use the desktop's own Night Light.
Every few seconds Tramonto checks that its colours are still there and puts them back if something reset them (as the Mac app does).

## Features (0.1)

Same schedule engine as the Mac app (ported from Swift): sunrise/sunset offline, evening 3400 K, late night 2700 K from 23:00, 60-minute transition, manual warmer/cooler until the next day/night change, pause 1 h or until sunrise.
Location comes from the system time zone (tzdata `zone1970.tab`), or `latitude`/`longitude` in `~/.config/tramonto/config.toml`.
Tray menu (StatusNotifierItem; on GNOME it needs the AppIndicator extension, preinstalled on Ubuntu). Global hotkeys are not possible on Wayland, so `tramonto warmer|cooler|toggle|pause|resume` are meant to be bound in the desktop's keyboard settings.

Not yet: settings window, per-app exclusions, profiles.

## Build

```sh
rustup target add x86_64-unknown-linux-musl
cargo test
packaging/build.sh        # dist/: .deb, .rpm, AppImage, .tar.gz, SHA256SUMS, release JSON
```

The binary is fully static (musl, ~2.3 MB): one build runs on every distro. Packages need `dpkg-deb`, `rpmbuild`, `mksquashfs` (squashfs-tools), `python3`.

## Contributing and releases

See [CONTRIBUTING.md](CONTRIBUTING.md). `main` is protected: changes arrive only through pull requests with green checks and the maintainer's approval.
Releases: tag `vX.Y.Z` → the Release workflow publishes the packages on GitHub; `dist/release-X.Y.Z-x64.json` goes into `website/src/releases.json` in `get-tramonto`.

## Licence

Free software under the GNU GPL v3 or later (`LICENSE`). The Linux edition is free, with no paid tier.
"Tramonto" and the logo are trademarks of Intarmour® and not covered by the GPL: see `NOTICE.md`.

Contributions and bug reports are welcome via GitHub issues; security reports to security@intarmour.com.
