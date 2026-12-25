#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -ne 3 ]; then
  echo "Usage: $0 <version> <binary_path> <output_dir>" >&2
  exit 1
fi

VERSION="${1#v}"
BINARY_PATH="$2"
OUTPUT_DIR="$3"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/../.." && pwd)"

STAGE_DIR="$(mktemp -d)"
trap 'rm -rf "$STAGE_DIR"' EXIT

APPDIR="${STAGE_DIR}/miniserve-gui.AppDir"
mkdir -p \
  "${APPDIR}/usr/bin" \
  "${APPDIR}/usr/share/applications" \
  "${APPDIR}/usr/share/icons/hicolor/128x128/apps" \
  "${APPDIR}/usr/share/metainfo"

install -m 0755 "$BINARY_PATH" "${APPDIR}/usr/bin/miniserve-gui"
install -m 0644 "${SCRIPT_DIR}/miniserve-gui.desktop" "${APPDIR}/miniserve-gui.desktop"
install -m 0644 "${SCRIPT_DIR}/miniserve-gui.desktop" "${APPDIR}/usr/share/applications/miniserve-gui.desktop"
install -m 0644 "${ROOT_DIR}/packaging/icons/128x128.png" "${APPDIR}/miniserve-gui.png"
ln -sf miniserve-gui.png "${APPDIR}/.DirIcon"
install -m 0644 "${ROOT_DIR}/packaging/icons/128x128.png" "${APPDIR}/usr/share/icons/hicolor/128x128/apps/miniserve-gui.png"
install -m 0644 "${SCRIPT_DIR}/com.kim.miniserve-gui.metainfo.xml" "${APPDIR}/usr/share/metainfo/com.kim.miniserve-gui.metainfo.xml"

cat > "${APPDIR}/AppRun" <<'EOF'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "${HERE}/usr/bin/miniserve-gui" "$@"
EOF
chmod 0755 "${APPDIR}/AppRun"

mkdir -p "$OUTPUT_DIR"
OUT_APPIMAGE="${OUTPUT_DIR}/miniserve-gui_${VERSION}_amd64.AppImage"

if command -v appimagetool >/dev/null 2>&1; then
  APPIMAGETOOL="$(command -v appimagetool)"
else
  APPIMAGETOOL="${STAGE_DIR}/appimagetool-x86_64.AppImage"
  curl -fsSL -o "$APPIMAGETOOL" \
    "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage"
  chmod +x "$APPIMAGETOOL"
fi

ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$APPIMAGETOOL" "$APPDIR" "$OUT_APPIMAGE"
chmod 0755 "$OUT_APPIMAGE"
echo "Built AppImage: $OUT_APPIMAGE"
