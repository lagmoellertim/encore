#!/usr/bin/env bash
# Builds the universal macOS DMG from the arm64 and x64 Encore.app bundles.
#
# This is what `tauri build --target universal-apple-darwin` does, without
# compiling both architectures a third time: every Mach-O file in the bundle
# (the app binary and the ffmpeg sidecar) is merged with lipo, the app is
# re-signed, and the result is packed into a DMG with an Applications link.
#
# Usage: make-universal-dmg.sh <arm64 Encore.app> <x64 Encore.app> <out.dmg>
# Env:   SIGN_IDENTITY  codesign identity (default "-", ad-hoc, as tauri.conf.json)
set -euo pipefail

if [[ $# -ne 3 ]]; then
  echo "usage: $0 <arm64 Encore.app> <x64 Encore.app> <out.dmg>" >&2
  exit 2
fi
ARM_APP=${1%/}
X64_APP=${2%/}
OUT_DMG=$3
IDENTITY=${SIGN_IDENTITY:--}

WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
ROOT="$WORK/root"
APP="$ROOT/$(basename "$ARM_APP")"
mkdir -p "$ROOT"
cp -R "$ARM_APP" "$APP"

is_macho() { file -b "$1" | grep -q 'Mach-O'; }

# Merge every Mach-O file; check that everything else is identical.
merged=()
while IFS= read -r -d '' f; do
  rel=${f#"$ARM_APP"/}
  other="$X64_APP/$rel"
  [[ $rel == */_CodeSignature/* ]] && continue
  if [[ ! -f $other ]]; then
    echo "error: $rel exists only in the arm64 bundle" >&2
    exit 1
  fi
  if is_macho "$f"; then
    lipo -create -output "$APP/$rel" "$f" "$other"
    merged+=("$rel")
  elif ! cmp -s "$f" "$other"; then
    echo "error: $rel differs between the arm64 and x64 bundles" >&2
    exit 1
  fi
done < <(find "$ARM_APP" -type f -print0)

# Re-sign: nested binaries first, the app bundle (and its main executable) last.
# --preserve-metadata keeps the entitlements tauri signed the per-arch apps with.
main_exe="Contents/MacOS/$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$APP/Contents/Info.plist")"
for rel in "${merged[@]}"; do
  [[ $rel == "$main_exe" ]] && continue
  codesign --force --sign "$IDENTITY" --preserve-metadata=entitlements,requirements,flags,runtime "$APP/$rel"
done
codesign --force --sign "$IDENTITY" --preserve-metadata=entitlements,requirements,flags,runtime "$APP"
codesign --verify --deep --strict "$APP"

for rel in "${merged[@]}"; do
  echo "universal: $rel ($(lipo -archs "$APP/$rel"))"
done

ln -s /Applications "$ROOT/Applications"
volname=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleName' "$APP/Contents/Info.plist")
rm -f "$OUT_DMG"
hdiutil create -quiet -volname "$volname" -srcfolder "$ROOT" -fs HFS+ -format UDZO "$OUT_DMG"
echo "wrote $OUT_DMG"
