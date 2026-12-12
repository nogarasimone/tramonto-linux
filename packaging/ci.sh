#!/usr/bin/env bash
# CI entry point.  packaging/ci.sh check    -> cargo fmt --check, clippy -D warnings, tests
#                  packaging/ci.sh package  -> packaging/build.sh (dist/)
# Runs natively (GitHub-hosted Ubuntu); TRAMONTO_DOCKER=1 builds inside packaging/Dockerfile instead.
set -euo pipefail
cd "$(dirname "$0")/.."
MODE=${1:-package}
case "$MODE" in
  check) CMD="cargo fmt --all --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked" ;;
  package) CMD="packaging/build.sh" ;;
  *) echo "usage: $0 check|package" >&2; exit 2 ;;
esac
if [ "${TRAMONTO_DOCKER:-0}" = 1 ]; then
  docker build -q -t tramonto-linux-build packaging >/dev/null
  docker run --rm -v "$PWD:/src" -v tramonto-cargo-registry:/opt/cargo/registry \
    tramonto-linux-build sh -c "git config --global --add safe.directory /src; status=0; $CMD || status=\$?; \
      chown -R $(id -u):$(id -g) /src; exit \$status"
else
  export PATH="$HOME/.cargo/bin:$PATH:/usr/sbin"
  command -v cargo >/dev/null || { curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal; }
  rustup component add rustfmt clippy >/dev/null
  rustup target add x86_64-unknown-linux-musl >/dev/null
  if [ "$MODE" = package ]; then
    for t in dpkg-deb rpmbuild mksquashfs python3; do
      command -v "$t" >/dev/null || { echo "missing $t on the runner (apt install dpkg rpm squashfs-tools python3)" >&2; exit 1; }
    done
  fi
  sh -c "$CMD"
fi
