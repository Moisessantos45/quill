#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

APP_NAME="quill"
VERSION="0.1.0"
ARCH="$(dpkg --print-architecture 2>/dev/null || echo "amd64")"
PKG_DIR="$ROOT_DIR/target/deb_pkg/${APP_NAME}_${VERSION}_${ARCH}"
DEB_FILE="$ROOT_DIR/target/${APP_NAME}_${VERSION}_${ARCH}.deb"

cargo build --release

rm -rf "$PKG_DIR"
mkdir -p "$PKG_DIR/DEBIAN"
mkdir -p "$PKG_DIR/usr/bin"
mkdir -p "$PKG_DIR/usr/share/applications"
mkdir -p "$PKG_DIR/usr/share/pixmaps"
mkdir -p "$PKG_DIR/usr/share/icons/hicolor/scalable/apps"

install -m 755 "$ROOT_DIR/target/release/quill" "$PKG_DIR/usr/bin/quill"
install -m 644 "$ROOT_DIR/assets/quill.desktop" "$PKG_DIR/usr/share/applications/quill.desktop"
install -m 644 "$ROOT_DIR/assets/quill.svg" "$PKG_DIR/usr/share/icons/hicolor/scalable/apps/quill.svg"
install -m 644 "$ROOT_DIR/assets/icon-256.png" "$PKG_DIR/usr/share/pixmaps/quill.png"

for size in 16 24 32 48 64 128 256 512; do
    if [ -f "$ROOT_DIR/assets/icon-${size}.png" ]; then
        dir="$PKG_DIR/usr/share/icons/hicolor/${size}x${size}/apps"
        mkdir -p "$dir"
        install -m 644 "$ROOT_DIR/assets/icon-${size}.png" "$dir/quill.png"
    fi
done

cat > "$PKG_DIR/DEBIAN/control" <<EOF
Package: $APP_NAME
Version: $VERSION
Section: editors
Priority: optional
Architecture: $ARCH
Depends: libc6, libx11-6, libfontconfig1
Maintainer: Moises Santos <https://github.com/Moisessantos45>
Description: Editor y visor nativo de Markdown con renderizado Mermaid
 Quill es un editor y visor ultrarrápido y ligero para documentos Markdown
 con pestañas, renderizado en vivo de diagramas Mermaid, resaltado de código
 y estilo moderno Wayland / CSD.
EOF

cat > "$PKG_DIR/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
if which update-desktop-database >/dev/null 2>&1; then
    update-desktop-database -q /usr/share/applications || true
fi
if which gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
fi
if which update-mime-database >/dev/null 2>&1; then
    update-mime-database /usr/share/mime || true
fi
EOF
chmod 755 "$PKG_DIR/DEBIAN/postinst"

cat > "$PKG_DIR/DEBIAN/postrm" <<'EOF'
#!/bin/sh
set -e
if which update-desktop-database >/dev/null 2>&1; then
    update-desktop-database -q /usr/share/applications || true
fi
if which gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
fi
EOF
chmod 755 "$PKG_DIR/DEBIAN/postrm"

dpkg-deb --build --root-owner-group "$PKG_DIR" "$DEB_FILE"

echo "Paquete Debian generado con exito: $DEB_FILE"
