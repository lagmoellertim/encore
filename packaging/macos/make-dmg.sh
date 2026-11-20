#!/usr/bin/env bash
# Packs an Encore.app into the branded DMG (dark background, drag-to-Applications layout).
#
# Tauri's own DMG bundler can't do this reliably (no icon size, the background is dropped
# for multi-resolution TIFFs), so every macOS DMG is built here with dmgbuild, which writes
# the window layout without driving Finder and so also works headless on CI.
#
# Usage: make-dmg.sh <Encore.app> <out.dmg>
# Env:   DMGBUILD  dmgbuild command (default "dmgbuild"; e.g. "uvx dmgbuild")
# The artwork lives in packaging/macos/dmg (background.svg is the source of background.tiff).
set -euo pipefail

if [[ $# -ne 2 ]]; then
  echo "usage: $0 <Encore.app> <out.dmg>" >&2
  exit 2
fi
APP=$(cd "$(dirname "${1%/}")" && pwd)/$(basename "${1%/}")
OUT_DMG=$2
HERE=$(cd "$(dirname "$0")" && pwd)
DMGBUILD=${DMGBUILD:-dmgbuild}

volname=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleName' "$APP/Contents/Info.plist")
rm -f "$OUT_DMG"
$DMGBUILD -s "$HERE/dmg/dmgbuild-settings.py" \
  -D "app=$APP" -D "background=$HERE/dmg/background.tiff" "$volname" "$OUT_DMG"
echo "wrote $OUT_DMG"
