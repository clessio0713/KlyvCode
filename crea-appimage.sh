#!/bin/sh
# Crea KlyvCode-x86_64.AppImage (Linux, 64 bit). Uso: ./crea-appimage.sh
# Serve Rust (cargo). appimagetool si usa se è già installato, altrimenti si scarica
# dalla pagina ufficiale https://github.com/AppImage/appimagetool (solo con il permesso: scrivi «si»).
set -e
cd "$(dirname "$0")"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
echo "KlyvCode $VERSION: compilazione..."
cargo build --release -p klyvcode-app -p klyvcode-cli --bin klyvcode-ide --bin klyvcode
APPDIR=target/KlyvCode.AppDir
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/icons/hicolor/256x256/apps" "$APPDIR/usr/share/applications"
cp target/release/klyvcode-ide target/release/klyvcode "$APPDIR/usr/bin/"
cp packaging/linux/AppRun "$APPDIR/AppRun"
cp packaging/linux/klyvcode.desktop "$APPDIR/klyvcode.desktop"
cp packaging/linux/klyvcode.desktop "$APPDIR/usr/share/applications/"
cp assets/logo-icon.png "$APPDIR/klyvcode.png"
cp assets/logo-icon.png "$APPDIR/usr/share/icons/hicolor/256x256/apps/klyvcode.png"
printf 'version=%s\nplatform=linux-x86_64\n' "$VERSION" > "$APPDIR/usr/bin/VERSION"
TOOL=$(command -v appimagetool || true)
if [ -z "$TOOL" ]; then
  TOOL=target/appimagetool-x86_64.AppImage
  if [ ! -x "$TOOL" ]; then
    printf "appimagetool non c'è. Lo scarico da github.com/AppImage/appimagetool? (si/no) "
    read RISPOSTA
    [ "$RISPOSTA" = "si" ] || { echo "Annullato: la cartella pronta è $APPDIR"; exit 1; }
    curl -fL -o "$TOOL" https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
    chmod +x "$TOOL"
  fi
fi
ARCH=x86_64 "$TOOL" --appimage-extract-and-run "$APPDIR" KlyvCode-x86_64.AppImage 2>/dev/null \
  || ARCH=x86_64 "$TOOL" "$APPDIR" KlyvCode-x86_64.AppImage
sha256sum KlyvCode-x86_64.AppImage | sed 's|  .*|  KlyvCode-x86_64.AppImage|' > KlyvCode-x86_64.AppImage.sha256
echo "Fatto: KlyvCode-x86_64.AppImage ($(cat KlyvCode-x86_64.AppImage.sha256 | cut -c1-16)…)"
