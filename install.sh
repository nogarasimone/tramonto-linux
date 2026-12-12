#!/bin/sh
# Tramonto™ for Linux installer.
#   curl -fsSL https://raw.githubusercontent.com/nogarasimone/tramonto-linux/main/install.sh | sh
# Picks the right package for your distribution from the latest GitHub release and checks its SHA-256:
#   apt (Ubuntu, Debian, Mint…) -> .deb    dnf (Fedora, RHEL…) / zypper (openSUSE) -> .rpm
#   anything else, or --user     -> AppImage in ~/.local/bin (no root needed)
# Options: --user (AppImage, no sudo)  --version X.Y.Z  --uninstall
set -eu

REPO="nogarasimone/tramonto-linux"
MODE=auto
VERSION=""
while [ $# -gt 0 ]; do
  case "$1" in
    --user) MODE=user ;;
    --version) shift; VERSION="${1#v}" ;;
    --uninstall) MODE=uninstall ;;
    -h|--help) sed -n '2,8p' "$0" 2>/dev/null || true; exit 0 ;;
    *) echo "unknown option: $1" >&2; exit 2 ;;
  esac
  shift
done

say() { printf '\033[1;33m==>\033[0m %s\n' "$*"; }
die() { printf 'tramonto install: %s\n' "$*" >&2; exit 1; }
have() { command -v "$1" >/dev/null 2>&1; }

SUDO=""
if [ "$(id -u)" -ne 0 ]; then
  if have sudo; then SUDO=sudo; elif have doas; then SUDO=doas; fi
fi

if [ "$MODE" = uninstall ]; then
  have tramonto && tramonto quit >/dev/null 2>&1 || true
  if have dpkg && dpkg -s tramonto >/dev/null 2>&1; then $SUDO apt-get remove -y tramonto
  elif have rpm && rpm -q tramonto >/dev/null 2>&1; then
    if have dnf; then $SUDO dnf remove -y tramonto; else $SUDO zypper -n remove tramonto; fi
  fi
  rm -f "$HOME/.local/bin/tramonto" "$HOME/.local/share/applications/tramonto.desktop" \
        "$HOME/.local/share/icons/hicolor/256x256/apps/tramonto.png" "$HOME/.config/autostart/tramonto.desktop"
  say "Tramonto removed. Your settings are still in ~/.config/tramonto (delete that folder to forget them)."
  exit 0
fi

case "$(uname -m)" in
  x86_64|amd64) DEB_ARCH=amd64; RPM_ARCH=x86_64; AI_ARCH=x86_64; NICE=x64 ;;
  *) die "only x86_64 builds are published for now ($(uname -m) detected)" ;;
esac

if have curl; then fetch() { curl -fsSL --retry 3 -o "$2" "$1"; }; get() { curl -fsSL --retry 3 "$1"; }
elif have wget; then fetch() { wget -q -O "$2" "$1"; }; get() { wget -q -O- "$1"; }
else die "curl or wget is needed"; fi

if [ -z "$VERSION" ]; then
  VERSION=$(get "https://api.github.com/repos/$REPO/releases/latest" | sed -n 's/.*"tag_name": *"v\{0,1\}\([^"]*\)".*/\1/p' | head -1)
  [ -n "$VERSION" ] || die "could not find the latest release"
fi
BASE="${TRAMONTO_BASE_URL:-https://github.com/$REPO/releases/download/v$VERSION}"

if [ "$MODE" = auto ]; then
  if have apt-get && have dpkg; then MODE=deb
  elif have dnf || have zypper; then MODE=rpm
  else MODE=user; fi
  if [ "$MODE" != user ] && [ "$(id -u)" -ne 0 ] && [ -z "$SUDO" ]; then MODE=user; fi
fi
case "$MODE" in
  deb) FILE="tramonto_${VERSION}_${DEB_ARCH}.deb" ;;
  rpm) FILE="tramonto-${VERSION}-1.${RPM_ARCH}.rpm" ;;
  user) FILE="Tramonto-${VERSION}-${AI_ARCH}.AppImage" ;;
esac

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
say "Downloading Tramonto $VERSION ($FILE)"
fetch "$BASE/$FILE" "$TMP/$FILE"
fetch "$BASE/SHA256SUMS-$VERSION-$NICE.txt" "$TMP/SHA256SUMS"
WANT=$(grep " $FILE\$" "$TMP/SHA256SUMS" | cut -d' ' -f1)
if have sha256sum; then GOT=$(sha256sum "$TMP/$FILE" | cut -d' ' -f1); else GOT=$(shasum -a 256 "$TMP/$FILE" | cut -d' ' -f1); fi
[ -n "$WANT" ] && [ "$WANT" = "$GOT" ] || die "checksum mismatch for $FILE, not installing"

have tramonto && tramonto quit >/dev/null 2>&1 || true
case "$MODE" in
  deb) say "Installing with apt"; $SUDO apt-get install -y "$TMP/$FILE" ;;
  rpm)
    if have dnf; then say "Installing with dnf"; $SUDO dnf install -y "$TMP/$FILE"
    else say "Installing with zypper"; $SUDO zypper -n install --allow-unsigned-rpm "$TMP/$FILE"; fi ;;
  user)
    say "Installing the AppImage in ~/.local/bin"
    mkdir -p "$HOME/.local/bin" "$HOME/.local/share/applications" "$HOME/.local/share/icons/hicolor/256x256/apps"
    install -m 755 "$TMP/$FILE" "$HOME/.local/bin/tramonto"
    fetch "https://raw.githubusercontent.com/$REPO/v$VERSION/assets/icons/tramonto-256.png" \
      "$HOME/.local/share/icons/hicolor/256x256/apps/tramonto.png" || true
    sed "s|^Exec=tramonto|Exec=$HOME/.local/bin/tramonto|" > "$HOME/.local/share/applications/tramonto.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Tramonto
Comment=Warmer screen colours at sunset
Exec=tramonto
Icon=tramonto
Terminal=false
Categories=Utility;
DESKTOP
    case ":$PATH:" in *":$HOME/.local/bin:"*) ;; *) say "Add ~/.local/bin to your PATH to use the tramonto command." ;; esac ;;
esac

say "Done. Tramonto $VERSION is installed: open it from your applications menu, or run: tramonto"
say "Check your desktop is supported with: tramonto doctor"
