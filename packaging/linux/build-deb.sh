#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -ne 3 ]; then
  echo "Usage: $0 <version> <binary_path> <output_dir>" >&2
  exit 1
fi

VERSION="${1#v}"
DEB_VERSION="${VERSION/-/\~}"
BINARY_PATH="$2"
OUTPUT_DIR="$3"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/../.." && pwd)"

PKG_NAME="miniserve-gui"
ARCH="amd64"
STAGE_DIR="$(mktemp -d)"
trap 'rm -rf "$STAGE_DIR"' EXIT

PKG_ROOT="${STAGE_DIR}/${PKG_NAME}_${VERSION}_${ARCH}"
mkdir -p \
  "${PKG_ROOT}/DEBIAN" \
  "${PKG_ROOT}/usr/bin" \
  "${PKG_ROOT}/usr/share/applications" \
  "${PKG_ROOT}/usr/share/icons/hicolor/32x32/apps" \
  "${PKG_ROOT}/usr/share/icons/hicolor/128x128/apps" \
  "${PKG_ROOT}/usr/share/metainfo"

install -m 0755 "$BINARY_PATH" "${PKG_ROOT}/usr/bin/miniserve-gui"
install -m 0644 "${SCRIPT_DIR}/miniserve-gui.desktop" "${PKG_ROOT}/usr/share/applications/miniserve-gui.desktop"
install -m 0644 "${ROOT_DIR}/packaging/icons/32x32.png" "${PKG_ROOT}/usr/share/icons/hicolor/32x32/apps/miniserve-gui.png"
install -m 0644 "${ROOT_DIR}/packaging/icons/128x128.png" "${PKG_ROOT}/usr/share/icons/hicolor/128x128/apps/miniserve-gui.png"
install -m 0644 "${SCRIPT_DIR}/com.kim.miniserve-gui.metainfo.xml" "${PKG_ROOT}/usr/share/metainfo/com.kim.miniserve-gui.metainfo.xml"

INSTALLED_SIZE="$(du -sk "${PKG_ROOT}/usr" | awk '{print $1}')"

cat > "${PKG_ROOT}/DEBIAN/control" <<EOF
Package: ${PKG_NAME}
Version: ${DEB_VERSION}
Section: utils
Priority: optional
Architecture: ${ARCH}
Installed-Size: ${INSTALLED_SIZE}
Maintainer: kim <https://github.com/ISuuuu/miniserve-gui>
Depends: libc6, libssl3t64 | libssl3, libvulkan1, libfontconfig1, libxkbcommon0, libxkbcommon-x11-0, libxcb1, libwayland-client0, libdbus-1-3
Homepage: https://github.com/ISuuuu/miniserve-gui
Description: A lightweight cross-platform file sharing GUI for miniserve
 miniserve-gui is a lightweight cross-platform desktop GUI client for miniserve,
 built with Rust and gpui-kit, providing easy file sharing via web interface
 and QR code.
EOF

mkdir -p "$OUTPUT_DIR"
OUT_DEB="${OUTPUT_DIR}/${PKG_NAME}_${VERSION}_${ARCH}.deb"
dpkg-deb --root-owner-group -Zxz -z9 --build "$PKG_ROOT" "$OUT_DEB"
echo "Built DEB: $OUT_DEB"
