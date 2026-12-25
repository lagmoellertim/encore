#!/usr/bin/env bash
# Puts the programs Encore carries into a folder: ffmpeg (video, unusual audio) and uv (plugins in Python),
# each with its licence.
#
# Usage: fetch-tools.sh <rust target> <folder>
# uv's checksums are in packaging/uv.sha256; bump them with UV_VERSION.
set -euo pipefail
FFMPEG_VERSION=9.0.2
UV_VERSION=0.13.13
TARGET=$1
mkdir -p "$2"
OUT=$(cd "$2" && pwd)
HERE=$(cd "$(dirname "$0")" && pwd)
case $TARGET in
  aarch64-apple-darwin) ffmpeg=osx-arm64 ;;
  x86_64-apple-darwin) ffmpeg=osx-x64 ;;
  aarch64-pc-windows-msvc) ffmpeg=windows-arm64 ;;
  x86_64-pc-windows-msvc) ffmpeg=windows-x64 ;;
  aarch64-unknown-linux-gnu) ffmpeg=linux-arm64 ;;
  x86_64-unknown-linux-gnu) ffmpeg=linux-x64 ;;
  *) echo "no ffmpeg for $TARGET" >&2; exit 2 ;;
esac
exe=
archive=tar.gz
if [[ $TARGET == *windows* ]]; then exe=.exe; archive=zip; fi

WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
cd "$WORK"
# Git Bash on Windows has no unzip; 7z is on GitHub's machines
unpack() { if command -v unzip > /dev/null; then unzip -q "$1" -d "$2"; else 7z x -y "-o$2" "$1" > /dev/null; fi; }
sha256() { if command -v sha256sum > /dev/null; then sha256sum "$@"; else shasum -a 256 "$@"; fi; }

curl -fsSL --retry 3 "https://github.com/Tyrrrz/FFmpegBin/releases/download/$FFMPEG_VERSION/ffmpeg-$ffmpeg.zip" -o ffmpeg.zip
unpack ffmpeg.zip ffmpeg
install -m755 "ffmpeg/ffmpeg$exe" "$OUT/ffmpeg$exe"
licence=$(find ffmpeg -maxdepth 2 \( -iname 'LICENSE*' -o -iname 'COPYING*' \) | head -n1)
if [ -n "$licence" ]; then
  install -m644 "$licence" "$OUT/LICENSE.ffmpeg.txt"
else
  curl -fsSL --retry 3 https://raw.githubusercontent.com/FFmpeg/FFmpeg/master/LICENSE.md -o "$OUT/LICENSE.ffmpeg.txt"
fi

uv="uv-$TARGET.$archive"
curl -fsSL --retry 3 "https://github.com/astral-sh/uv/releases/download/$UV_VERSION/$uv" -o "$uv"
grep " $uv\$" "$HERE/uv.sha256" | tr -d '\r' | sha256 -c -
if [ "$archive" = zip ]; then unpack "$uv" uv; else mkdir uv && tar -xzf "$uv" -C uv --strip-components 1; fi
install -m755 "uv/uv$exe" "$OUT/uv$exe"
curl -fsSL --retry 3 "https://raw.githubusercontent.com/astral-sh/uv/$UV_VERSION/LICENSE-MIT" -o "$OUT/LICENSE.uv.txt"
