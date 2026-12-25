#!/usr/bin/env bash
# Renders the installer window's background (stage.svg) at the common Windows scalings; Setup takes the
# one nearest to its window. The PNGs are committed; run this after changing the SVG.
# Needs rsvg-convert (brew install librsvg).
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
for size in 100:497x360 133:663x480 166:828x600 213:1060x768; do
  wh=${size#*:}
  rsvg-convert --width "${wh%x*}" --height "${wh#*x}" "$HERE/stage.svg" -o "$HERE/stage-${size%%:*}.png"
done
