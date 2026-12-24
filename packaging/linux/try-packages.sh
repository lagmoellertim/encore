#!/usr/bin/env bash
# Plays an evening (tools/dev-harness/package-suite.ts) on the unpacked tarball and on the AppImage. For CI.
#
# Usage: try-packages.sh <version> <encore of the tarball> <AppImage> <folder for pictures and logs>
set -euo pipefail
suite() {
  "$(dirname "$0")/../virtual-screen.sh" node "$(dirname "$0")/../../tools/dev-harness/package-suite.ts" --slow "$@"
}
suite --version "$1" --out "$4/tarball" -- "$2"
# There is no FUSE on CI's machines
suite --version "$1" --out "$4/appimage" -- "$3" --appimage-extract-and-run
