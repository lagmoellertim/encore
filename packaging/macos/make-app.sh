#!/usr/bin/env bash
# Builds Encore.app from the compiled program and the tools it carries, and signs it.
#
# Usage: make-app.sh <folder with encore and libwebgpu_dawn.dylib> <folder from fetch-tools.sh> <version> <out folder>
# Env:   SIGN_IDENTITY  codesign identity (default "-", ad-hoc: there is no Apple Developer ID)
set -euo pipefail
BUILD=$1 TOOLS=$2 VERSION=$3 OUT=$4
IDENTITY=${SIGN_IDENTITY:--}
HERE=$(cd "$(dirname "$0")" && pwd)
ICONS=$HERE/../../apps/desktop/src-tauri/icons
APP=$OUT/Encore.app
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Frameworks" "$APP/Contents/Resources"

cp "$HERE/Info.plist" "$APP/Contents/Info.plist"
for key in CFBundleShortVersionString CFBundleVersion; do
  /usr/libexec/PlistBuddy -c "Set :$key $VERSION" "$APP/Contents/Info.plist"
done
install -m755 "$BUILD/encore" "$TOOLS/ffmpeg" "$TOOLS/uv" "$APP/Contents/MacOS/"
install -m755 "$BUILD/libwebgpu_dawn.dylib" "$APP/Contents/Frameworks/"
install -m644 "$ICONS/icon.icns" "$TOOLS"/LICENSE.*.txt "$APP/Contents/Resources/"

# The inner programs first, the app last. The hardened runtime needs the entitlements for the mic.
sign() { codesign --force --sign "$IDENTITY" --options runtime "$@"; }
sign "$APP/Contents/Frameworks/libwebgpu_dawn.dylib"
for tool in ffmpeg uv; do sign --entitlements "$HERE/Entitlements.plist" "$APP/Contents/MacOS/$tool"; done
sign --entitlements "$HERE/Entitlements.plist" "$APP"
codesign --verify --deep --strict "$APP"
echo "wrote $APP"
