#!/usr/bin/env bash
# Builds the Linux packages into dist/: .deb, .rpm, AppImage, .tar.gz + SHA256SUMS.
# Needs: cargo with the x86_64-unknown-linux-musl target, dpkg-deb, rpmbuild, mksquashfs, python3, curl.
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
TARGET=${TARGET:-x86_64-unknown-linux-musl}
case "$TARGET" in
  x86_64-*) DEB_ARCH=amd64; RPM_ARCH=x86_64; AI_ARCH=x86_64; NICE=x64 ;;
  aarch64-*) DEB_ARCH=arm64; RPM_ARCH=aarch64; AI_ARCH=aarch64; NICE=arm64 ;;
  *) echo "unsupported target $TARGET" >&2; exit 1 ;;
esac
DIST=dist
STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$DIST"

echo "== tramonto $VERSION ($TARGET)"
cargo test --locked --quiet
cargo build --locked --release --target "$TARGET"
BIN=target/$TARGET/release/tramonto
python3 tools/third_party.py "$TARGET"

# Release date of this version, from CHANGELOG.md.
DATE=$(sed -n "s/^## \[$VERSION\] - \([0-9-]*\)/\1/p" CHANGELOG.md | head -1)
[ -n "$DATE" ] || { echo "CHANGELOG.md has no entry for $VERSION" >&2; exit 1; }

# Shared file tree (/usr).
ROOT=$STAGE/root
install -Dm755 "$BIN" "$ROOT/usr/bin/tramonto"
install -Dm644 packaging/tramonto.desktop "$ROOT/usr/share/applications/tramonto.desktop"
for s in 16 32 64 128 256 512; do
  install -Dm644 "assets/icons/tramonto-$s.png" "$ROOT/usr/share/icons/hicolor/${s}x${s}/apps/tramonto.png"
done
python3 tools/metainfo.py "$ROOT/usr/share/metainfo/com.intarmour.tramonto.metainfo.xml"
install -Dm644 LICENSE "$ROOT/usr/share/doc/tramonto/LICENSE"
install -Dm644 NOTICE.md "$ROOT/usr/share/doc/tramonto/NOTICE.md"
install -Dm644 THIRD-PARTY-NOTICES.txt "$ROOT/usr/share/doc/tramonto/THIRD-PARTY-NOTICES.txt"
install -Dm644 CHANGELOG.md "$ROOT/usr/share/doc/tramonto/CHANGELOG.md"
install -Dm644 README.md "$ROOT/usr/share/doc/tramonto/README.md"

# ---- .deb (Ubuntu, Debian, Mint, Pop!_OS, elementary, Zorin)
DEB=$STAGE/deb
cp -a "$ROOT" "$DEB"
{ echo "Tramonto - Copyright 2026 Simone Nogara (Intarmour). License: GPL-3.0-or-later, see /usr/share/common-licenses/GPL-3"; echo; cat NOTICE.md; } > "$DEB/usr/share/doc/tramonto/copyright"
rm "$DEB/usr/share/doc/tramonto/LICENSE"
python3 tools/changelog.py debian "$VERSION" | gzip -9n > "$DEB/usr/share/doc/tramonto/changelog.Debian.gz"
mkdir -p "$DEB/DEBIAN"
SIZE=$(du -sk "$DEB/usr" | cut -f1)
cat > "$DEB/DEBIAN/control" <<CTL
Package: tramonto
Version: $VERSION
Architecture: $DEB_ARCH
Maintainer: Intarmour <support@intarmour.com>
Installed-Size: $SIZE
Section: utils
Priority: optional
Recommends: xdg-utils
Suggests: gnome-shell-extension-appindicator
Homepage: https://get-tramonto.app
Description: warmer screen colours at sunset (f.lux alternative)
 Tramonto warms the screen at sunset and brings normal colours back at
 sunrise, with a gentle transition and a deeper tint late at night.
 Works on GNOME, KDE Plasma, Sway, Hyprland and X11 desktops.
CTL
cat > "$DEB/DEBIAN/postinst" <<'SH'
#!/bin/sh
set -e
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q /usr/share/icons/hicolor || true
command -v update-desktop-database >/dev/null && update-desktop-database -q || true
SH
cp "$DEB/DEBIAN/postinst" "$DEB/DEBIAN/postrm"
chmod 755 "$DEB/DEBIAN/postinst" "$DEB/DEBIAN/postrm"
find "$DEB" -type d -exec chmod 755 {} +
DEB_FILE=$DIST/tramonto_${VERSION}_${DEB_ARCH}.deb
dpkg-deb --root-owner-group -Zxz --build "$DEB" "$DEB_FILE" >/dev/null
echo "   $DEB_FILE"

# ---- .rpm (Fedora, openSUSE, RHEL/Alma/Rocky)
RPMTOP=$STAGE/rpm
mkdir -p "$RPMTOP"/{BUILD,RPMS,SOURCES,SPECS,SRPMS}
{
  cat <<SPEC
Name:           tramonto
Version:        $VERSION
Release:        1
Summary:        Warmer screen colours at sunset (f.lux alternative)
License:        GPL-3.0-or-later
URL:            https://get-tramonto.app
Vendor:         Intarmour
Packager:       Intarmour <support@intarmour.com>
BuildArch:      $RPM_ARCH
Recommends:     xdg-utils
AutoReqProv:    no

%description
Tramonto warms the screen at sunset and brings normal colours back at
sunrise, with a gentle transition and a deeper tint late at night.
Works on GNOME, KDE Plasma, Sway, Hyprland and X11 desktops.

%install
cp -a $ROOT/. %{buildroot}/

%files
/usr/bin/tramonto
/usr/share/applications/tramonto.desktop
/usr/share/icons/hicolor/*/apps/tramonto.png
/usr/share/metainfo/com.intarmour.tramonto.metainfo.xml
%license /usr/share/doc/tramonto/LICENSE
%license /usr/share/doc/tramonto/NOTICE.md
%doc /usr/share/doc/tramonto/THIRD-PARTY-NOTICES.txt
%doc /usr/share/doc/tramonto/CHANGELOG.md
%doc /usr/share/doc/tramonto/README.md

%changelog
SPEC
  python3 tools/changelog.py rpm "$VERSION"
} > "$RPMTOP/SPECS/tramonto.spec"
rpmbuild --quiet --define "_topdir $RPMTOP" --define "_build_id_links none" \
  --define "__strip /bin/true" --target "$RPM_ARCH" -bb "$RPMTOP/SPECS/tramonto.spec"
RPM_FILE=$DIST/tramonto-$VERSION-1.$RPM_ARCH.rpm
cp "$RPMTOP"/RPMS/"$RPM_ARCH"/tramonto-*.rpm "$RPM_FILE"
echo "   $RPM_FILE"

# ---- AppImage (any distro: Arch, Manjaro, Debian, Fedora, openSUSE, Void…)
APPDIR=$STAGE/Tramonto.AppDir
cp -a "$ROOT" "$APPDIR"
mv "$APPDIR/usr" "$APPDIR/usr.tmp"; mkdir -p "$APPDIR"; mv "$APPDIR/usr.tmp" "$APPDIR/usr"
cp packaging/tramonto.desktop "$APPDIR/tramonto.desktop"
cp assets/icons/tramonto-256.png "$APPDIR/tramonto.png"
ln -s tramonto.png "$APPDIR/.DirIcon"
cat > "$APPDIR/AppRun" <<'SH'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/tramonto" "$@"
SH
chmod 755 "$APPDIR/AppRun"
RUNTIME=${APPIMAGE_RUNTIME:-.cache/runtime-$AI_ARCH}
if [ ! -s "$RUNTIME" ]; then
  mkdir -p "$(dirname "$RUNTIME")"
  curl -fsSL -o "$RUNTIME" "https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-$AI_ARCH"
fi
mksquashfs "$APPDIR" "$STAGE/app.sqfs" -root-owned -noappend -comp zstd -quiet -no-progress >/dev/null
AI_FILE=$DIST/Tramonto-$VERSION-$AI_ARCH.AppImage
cat "$RUNTIME" "$STAGE/app.sqfs" > "$AI_FILE"
chmod 755 "$AI_FILE"
echo "   $AI_FILE"

# ---- tarball (manual install, AUR PKGBUILD source)
TAR=$STAGE/tramonto-$VERSION-linux-$NICE
mkdir -p "$TAR"
cp -a "$ROOT/usr" "$TAR/usr"
cp packaging/install.sh "$TAR/install.sh"
TAR_FILE=$DIST/tramonto-$VERSION-linux-$NICE.tar.gz
tar -C "$STAGE" --owner=0 --group=0 -czf "$TAR_FILE" "$(basename "$TAR")"
echo "   $TAR_FILE"

( cd "$DIST" && sha256sum tramonto_"$VERSION"_* tramonto-"$VERSION"* Tramonto-"$VERSION"* > SHA256SUMS-$VERSION-$NICE.txt )
python3 tools/release_json.py "$VERSION" "$DATE" "$DIST" > "$DIST/release-$VERSION-$NICE.json"
echo "== done: $DIST"
