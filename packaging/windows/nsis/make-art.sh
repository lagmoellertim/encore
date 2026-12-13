#!/usr/bin/env bash
# Renders the Windows installer artwork (NSIS sidebar and header) from its SVG sources.
# The BMPs are committed, like the DMG's background.tiff; run this after changing an SVG.
# Needs rsvg-convert and ImageMagick (brew install librsvg imagemagick). The SVGs hold no
# text: the wordmark is outlines (Bricolage Grotesque 800), so no font has to be installed.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

for name in sidebar header; do
  rsvg-convert "$HERE/$name.svg" -o "$TMP/$name.png"
  # NSIS loads only uncompressed 24-bit BMPs with no alpha.
  magick "$TMP/$name.png" -background white -alpha remove -alpha off -type TrueColor "BMP3:$HERE/$name.bmp"
  echo "wrote $HERE/$name.bmp"
done
