#!/usr/bin/env bash
# Kemas Pengatur OpenCode menjadi .deb Linux Mint.
# Binary harus sudah ter-build: cd src-tauri && cargo build --release
set -euo pipefail
umask 022
cd "$(dirname "$0")"
VER=$(python3 -c "import json;print(json.load(open('src-tauri/tauri.conf.json'))['version'])")
BIN=src-tauri/target/release/pengatur-opencode
[ -x "$BIN" ] || { echo "binary belum ada: $BIN"; exit 1; }
OUT=dist; rm -rf "$OUT"; mkdir -p "$OUT"
STAGE=$(mktemp -d)
mkdir -p "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" \
  "$STAGE/usr/share/icons/hicolor/32x32/apps" \
  "$STAGE/usr/share/icons/hicolor/128x128/apps" \
  "$STAGE/usr/share/icons/hicolor/256x256/apps" \
  "$STAGE/usr/share/icons/hicolor/512x512/apps" \
  "$STAGE/usr/share/doc/pengatur-opencode"
install -m755 "$BIN" "$STAGE/usr/bin/pengatur-opencode"
cp src-tauri/icons/32x32.png      "$STAGE/usr/share/icons/hicolor/32x32/apps/pengatur-opencode.png"
cp src-tauri/icons/128x128.png    "$STAGE/usr/share/icons/hicolor/128x128/apps/pengatur-opencode.png"
cp src-tauri/icons/128x128@2x.png "$STAGE/usr/share/icons/hicolor/256x256/apps/pengatur-opencode.png"
cp src-tauri/icons/icon.png       "$STAGE/usr/share/icons/hicolor/512x512/apps/pengatur-opencode.png"
cp PANDUAN.txt "$STAGE/usr/share/doc/pengatur-opencode/PANDUAN.txt"
cat > "$STAGE/usr/share/applications/pengatur-opencode.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=Pengatur OpenCode
GenericName=Konfigurasi Provider OpenCode
Comment=Deteksi otomatis dan terapkan provider, model, serta API key langsung ke OpenCode
Exec=pengatur-opencode
Icon=pengatur-opencode
Terminal=false
Categories=Utility;Development;
StartupWMClass=pengatur-opencode
DESK
SIZE=$(du -sk "$STAGE/usr" | cut -f1)
cat > "$STAGE/DEBIAN/control" <<CTRL
Package: pengatur-opencode
Version: $VER
Section: utils
Priority: optional
Architecture: amd64
Depends: libc6 (>= 2.39), libwebkit2gtk-4.1-0, libgtk-3-0t64 | libgtk-3-0, librsvg2-2
Installed-Size: $SIZE
Maintainer: NEO x AI
Description: Pengatur OpenCode — all-in-one untuk Linux Mint
 Aplikasi native yang mendeteksi konfigurasi OpenCode otomatis
 (format V1/V2, provider terpasang, API key lama) dan menerapkan
 provider bawaan maupun kustom, model, dan API key langsung
 tanpa berkas perantara. Bahasa Indonesia.
CTRL
DEB="$OUT/Pengatur-OpenCode-$VER-amd64.deb"
find "$STAGE" -type d -exec chmod 755 {} +
find "$STAGE/usr" -type f -exec chmod 644 {} +
chmod 755 "$STAGE/usr/bin/pengatur-opencode"
chmod 644 "$STAGE/DEBIAN/control"
dpkg-deb --build --root-owner-group "$STAGE" "$DEB" >/dev/null
echo "DEB: $DEB"
rm -rf "$STAGE"
ls -la "$OUT"
sha256sum "$DEB"
