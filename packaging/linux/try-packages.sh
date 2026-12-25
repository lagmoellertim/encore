#!/usr/bin/env bash
# Plays an evening (tests/app) on the unpacked tarball and on the AppImage. For CI.
#
# Usage: try-packages.sh <version> <encore of the tarball> <AppImage> <folder for pictures and logs>
set -euo pipefail
suite() {
  packaging/virtual-screen.sh uv run --project tests/app pytest tests/app --slow "$@"
}
suite --expect-version "$1" --out "$4/tarball" --encore "$2"
# There is no FUSE on CI's machines
suite --expect-version "$1" --out "$4/appimage" --encore "$3" --encore-arg=--appimage-extract-and-run
