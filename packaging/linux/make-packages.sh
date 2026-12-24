#!/usr/bin/env bash
# Builds the Linux tarball and the AppImage from the compiled program and the tools it carries.
#
# Usage: make-packages.sh <folder with encore and libwebgpu_dawn.so> <folder from fetch-tools.sh> <version> <out folder>
# Env:   ORT_LIB_PATH  ONNX Runtime's folder (scripts/onnxruntime.ts), for the licences
set -euo pipefail
BUILD=$1 TOOLS=$2 VERSION=$3
mkdir -p "$4"
OUT=$(cd "$4" && pwd)
HERE=$(cd "$(dirname "$0")" && pwd)
ID=de.lagmoellertim.encore
ICONS=$HERE/../../apps/desktop/src-tauri/icons
DESKTOP=$HERE/../flatpak/$ID.desktop
ARCH=$(uname -m)
APPIMAGETOOL=1.9.1
RUNTIME=20251108
case $ARCH in
  x86_64)
    tool_sha=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
    runtime_sha=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d ;;
  aarch64)
    tool_sha=f0837e7448a0c1e4e650a93bb3e85802546e60654ef287576f46c71c126a9158
    runtime_sha=00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444 ;;
esac
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

# What both hold: the program, and next to it what it looks for there
fill() {
  mkdir -p "$1"
  install -m755 "$BUILD/encore" "$BUILD/libwebgpu_dawn.so" "$TOOLS/ffmpeg" "$TOOLS/uv" "$1/"
  install -m644 "$TOOLS"/LICENSE.*.txt "$1/"
  mkdir -p "$1/licenses"
  install -m644 "$ORT_LIB_PATH"/licenses/* "$1/licenses/"
}

fill "$WORK/tar/encore"
install -m644 "$DESKTOP" "$ICONS/icon.png" "$ICONS/icon.svg" "$HERE/README.txt" "$WORK/tar/encore/"
tar -czf "$OUT/encore-$VERSION-linux-$ARCH.tar.gz" -C "$WORK/tar" encore

APP=$WORK/Encore.AppDir
fill "$APP/usr/bin"
install -Dm644 "$DESKTOP" "$APP/usr/share/applications/$ID.desktop"
install -Dm644 "$HERE/../flatpak/$ID.metainfo.xml" "$APP/usr/share/metainfo/$ID.appdata.xml"
install -Dm644 "$ICONS/icon.png" "$APP/usr/share/icons/hicolor/512x512/apps/$ID.png"
ln -s "usr/share/applications/$ID.desktop" "$APP/$ID.desktop"
ln -s "usr/share/icons/hicolor/512x512/apps/$ID.png" "$APP/$ID.png"
ln -s "$ID.png" "$APP/.DirIcon"
ln -s usr/bin/encore "$APP/AppRun"

cd "$WORK"
curl -fsSL --retry 3 "https://github.com/AppImage/appimagetool/releases/download/$APPIMAGETOOL/appimagetool-$ARCH.AppImage" -o appimagetool
curl -fsSL --retry 3 "https://github.com/AppImage/type2-runtime/releases/download/$RUNTIME/runtime-$ARCH" -o runtime
sha256sum -c - << EOF
$tool_sha  appimagetool
$runtime_sha  runtime
EOF
chmod +x appimagetool
ARCH=$ARCH VERSION=$VERSION ./appimagetool --appimage-extract-and-run --no-appstream --runtime-file runtime \
  "$APP" "$OUT/encore-$VERSION-linux-$ARCH.AppImage"
