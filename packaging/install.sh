#!/bin/sh
# Installs Tramonto from this folder into /usr/local (or PREFIX). Run with sudo.
set -e
PREFIX=${PREFIX:-/usr/local}
HERE=$(dirname "$(readlink -f "$0")")
install -Dm755 "$HERE/usr/bin/tramonto" "$PREFIX/bin/tramonto"
install -Dm644 "$HERE/usr/share/applications/tramonto.desktop" "$PREFIX/share/applications/tramonto.desktop"
for d in "$HERE"/usr/share/icons/hicolor/*/apps; do
  s=$(basename "$(dirname "$d")")
  install -Dm644 "$d/tramonto.png" "$PREFIX/share/icons/hicolor/$s/apps/tramonto.png"
done
echo "Tramonto installed in $PREFIX. Start it from your applications menu or run: tramonto"
