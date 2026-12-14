#!/usr/bin/env bash
# Renders the Windows installer artwork (NSIS sidebar and header) from its SVG sources.
# The BMPs are committed, like the DMG's background.tiff; run this after changing an SVG.
# Needs rsvg-convert and ImageMagick (brew install librsvg imagemagick). The SVGs hold no
# text: the wordmark is outlines (Bricolage Grotesque 800), so no font has to be installed.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

# Rendered at 2x: the installer is DPI-aware, and NSIS fits each bitmap to its control without
# smoothing. A 1x bitmap turns blocky at 125-200% scaling; a 2x one is scaled down instead and stays
# sharp there, a little rougher at exactly 100%. Larger renders fray at 100-150%.
for name in sidebar header; do
  rsvg-convert --zoom 2 "$HERE/$name.svg" -o "$TMP/$name.png"
  # NSIS loads only uncompressed 24-bit BMPs with no alpha.
  magick "$TMP/$name.png" -background white -alpha remove -alpha off -type TrueColor "BMP3:$HERE/$name.bmp"
  echo "wrote $HERE/$name.bmp"
done
