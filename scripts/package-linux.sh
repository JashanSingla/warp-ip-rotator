#!/usr/bin/env bash
set -euo pipefail

# Usage:
#   scripts/package-linux.sh cli-tui <arch> [--baseline]
#   scripts/package-linux.sh desktop <arch> <format>
# arch: x64|arm64
# format (desktop): appimage|deb|rpm

MODE=${1:?mode required}
ARCH=${2:?arch required}
shift 2 || true

BASELINE=0
FORMAT=""
if [[ "$MODE" == "cli-tui" ]]; then
  if [[ "${1:-}" == "--baseline" ]]; then BASELINE=1; fi
elif [[ "$MODE" == "desktop" ]]; then
  FORMAT=${1:?desktop format required}
else
  echo "unknown mode: $MODE" >&2
  exit 2
fi

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$ROOT"
VERSION=$(grep '^version' Cargo.toml | head -1 | sed 's/.*"\(.*\)"/\1/')
DIST="$ROOT/dist/release"
mkdir -p "$DIST"

case "$ARCH" in
  x64)
    TARGET="x86_64-unknown-linux-gnu"
    DEB_ARCH="amd64"
    RPM_ARCH="x86_64"
    APPIMAGE_ARCH="x86_64"
    ;;
  arm64)
    TARGET="aarch64-unknown-linux-gnu"
    DEB_ARCH="arm64"
    RPM_ARCH="aarch64"
    APPIMAGE_ARCH="arm64"
    ;;
  *)
    echo "unsupported arch: $ARCH" >&2
    exit 2
    ;;
esac

export CARGO_TARGET_DIR="$ROOT/target"
CONFIG=(--config /tmp/opencode/cargo-patch.toml)
if [[ ! -f /tmp/opencode/cargo-patch.toml ]]; then
  CONFIG=()
fi

if [[ "$MODE" == "cli-tui" ]]; then
  NAME="warp-ip-rotator-linux-${ARCH}"
  [[ $BASELINE -eq 1 ]] && NAME="warp-ip-rotator-linux-x64-baseline"
  if [[ $BASELINE -eq 1 ]]; then
    export RUSTFLAGS="${RUSTFLAGS:-} -C target-cpu=x86-64"
  fi
  cargo build --release --no-default-features --features cli --bin warp-ip-rotator --target "$TARGET" "${CONFIG[@]}"
  BIN="$CARGO_TARGET_DIR/$TARGET/release/warp-ip-rotator"
  STAGE=$(mktemp -d)
  mkdir -p "$STAGE/$NAME"
  cp "$BIN" "$STAGE/$NAME/warp-ip-rotator"
  cp README.md LICENSE "$STAGE/$NAME/" 2>/dev/null || true
  cp README.md "$STAGE/$NAME/" 2>/dev/null || true
  cp warp-ip-rotator.sh "$STAGE/$NAME/" 2>/dev/null || true
  tar -C "$STAGE" -czf "$DIST/$NAME.tar.gz" "$NAME"
  rm -rf "$STAGE"
  echo "$DIST/$NAME.tar.gz"
  exit 0
fi

# desktop
cargo build --release --no-default-features --features gui --bin warp-ip-rotator-desktop --target "$TARGET" "${CONFIG[@]}"
BIN="$CARGO_TARGET_DIR/$TARGET/release/warp-ip-rotator-desktop"

make_desktop_file() {
  cat <<DESK
[Desktop Entry]
Type=Application
Name=WARP IP Rotator
Comment=Rotate Cloudflare WARP IP
Exec=warp-ip-rotator-desktop
Icon=warp-ip-rotator
Categories=Utility;Network;
Terminal=false
DESK
}

case "$FORMAT" in
  appimage)
    ASSET="warp-ip-rotator-desktop-linux-${APPIMAGE_ARCH}.AppImage"
    APPDIR=$(mktemp -d)
    mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/icons/hicolor/256x256/apps"
    cp "$BIN" "$APPDIR/usr/bin/warp-ip-rotator-desktop"
    make_desktop_file > "$APPDIR/usr/share/applications/warp-ip-rotator.desktop"
    cp "$APPDIR/usr/share/applications/warp-ip-rotator.desktop" "$APPDIR/warp-ip-rotator.desktop"
    cp assets/logo.png "$APPDIR/usr/share/icons/hicolor/256x256/apps/warp-ip-rotator.png"
    cp assets/logo.png "$APPDIR/warp-ip-rotator.png"
    cp assets/logo.png "$APPDIR/.DirIcon"
    cat > "$APPDIR/AppRun" <<'RUN'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/warp-ip-rotator-desktop" "$@"
RUN
    chmod +x "$APPDIR/AppRun"
    chmod -R a+rX "$APPDIR"
    : "${APPIMAGETOOL:=appimagetool}"
    ARCH="$APPIMAGE_ARCH" "$APPIMAGETOOL" "$APPDIR" "$DIST/$ASSET"
    rm -rf "$APPDIR"
    echo "$DIST/$ASSET"
    ;;
  deb)
    ASSET="warp-ip-rotator-desktop-linux-${DEB_ARCH}.deb"
    PKGDIR=$(mktemp -d)
    mkdir -p "$PKGDIR/DEBIAN" "$PKGDIR/usr/bin" "$PKGDIR/usr/share/applications" "$PKGDIR/usr/share/icons/hicolor/256x256/apps" "$PKGDIR/usr/share/doc/warp-ip-rotator"
    cp "$BIN" "$PKGDIR/usr/bin/warp-ip-rotator-desktop"
    make_desktop_file > "$PKGDIR/usr/share/applications/warp-ip-rotator.desktop"
    cp assets/logo.png "$PKGDIR/usr/share/icons/hicolor/256x256/apps/warp-ip-rotator.png"
    cp README.md "$PKGDIR/usr/share/doc/warp-ip-rotator/README.md" 2>/dev/null || true
    cat > "$PKGDIR/DEBIAN/control" <<EOF
Package: warp-ip-rotator-desktop
Version: ${VERSION}
Section: net
Priority: optional
Architecture: ${DEB_ARCH}
Maintainer: Jashan Singla <janusingla3007@gmail.com>
Depends: curl, libc6, libxkbcommon0, libxkbcommon-x11-0, libxcb1
Recommends: cloudflare-warp
Description: WARP IP Rotator Desktop (GUI)
 A small Cloudflare WARP IP rotation desktop widget (GUI only).
EOF
    chmod 755 "$PKGDIR/DEBIAN"
    dpkg-deb --build --root-owner-group "$PKGDIR" "$DIST/$ASSET"
    rm -rf "$PKGDIR"
    echo "$DIST/$ASSET"
    ;;
  rpm)
    ASSET="warp-ip-rotator-desktop-linux-${RPM_ARCH}.rpm"
    RPMTOP=$(mktemp -d)
    mkdir -p "$RPMTOP/BUILD" "$RPMTOP/RPMS" "$RPMTOP/SOURCES" "$RPMTOP/SPECS" "$RPMTOP/SRPMS" "$RPMTOP/pkg/usr/bin" "$RPMTOP/pkg/usr/share/applications" "$RPMTOP/pkg/usr/share/icons/hicolor/256x256/apps"
    cp "$BIN" "$RPMTOP/pkg/usr/bin/warp-ip-rotator-desktop"
    make_desktop_file > "$RPMTOP/pkg/usr/share/applications/warp-ip-rotator.desktop"
    cp assets/logo.png "$RPMTOP/pkg/usr/share/icons/hicolor/256x256/apps/warp-ip-rotator.png"
    cat > "$RPMTOP/SPECS/warp-ip-rotator-desktop.spec" <<SPEC
Name: warp-ip-rotator-desktop
Version: ${VERSION}
Release: 1
Summary: WARP IP Rotator Desktop (GUI)
License: MIT
BuildArch: ${RPM_ARCH}
Requires: curl, libxcb, libxkbcommon, libxkbcommon-x11

%description
A small Cloudflare WARP IP rotation desktop widget (GUI only).

%install
mkdir -p %{buildroot}/usr/bin %{buildroot}/usr/share/applications %{buildroot}/usr/share/icons/hicolor/256x256/apps
cp ${RPMTOP}/pkg/usr/bin/warp-ip-rotator-desktop %{buildroot}/usr/bin/warp-ip-rotator-desktop
cp ${RPMTOP}/pkg/usr/share/applications/warp-ip-rotator.desktop %{buildroot}/usr/share/applications/warp-ip-rotator.desktop
cp ${RPMTOP}/pkg/usr/share/icons/hicolor/256x256/apps/warp-ip-rotator.png %{buildroot}/usr/share/icons/hicolor/256x256/apps/warp-ip-rotator.png

%files
/usr/bin/warp-ip-rotator-desktop
/usr/share/applications/warp-ip-rotator.desktop
/usr/share/icons/hicolor/256x256/apps/warp-ip-rotator.png
SPEC
    rpmbuild --define "_topdir $RPMTOP" --define "__os_install_post %{nil}" -bb "$RPMTOP/SPECS/warp-ip-rotator-desktop.spec"
    find "$RPMTOP/RPMS" -name '*.rpm' -exec cp {} "$DIST/$ASSET" \;
    rm -rf "$RPMTOP"
    echo "$DIST/$ASSET"
    ;;
  *)
    echo "unknown format: $FORMAT" >&2
    exit 2
    ;;
esac
