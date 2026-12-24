#!/usr/bin/env bash
# Lets a packaged Encore update itself for real: an installed copy finds the signed package on a server of this machine,
# puts it in its own place and starts it. For CI, on macOS and Linux (Windows: try-update.ps1).
#
# Usage: try-update.sh <folder with the packages, their .sig files and latest.json> <package> <picture.png>
set -euo pipefail
FILES=$(cd "$1" && pwd) PACKAGE=$2 PICTURE=$3
PORT=8123
if [[ $(uname) == Linux && -z ${DISPLAY:-} ]]; then
  exec xvfb-run -a -s '-noreset -screen 0 1280x720x24' "$0" "$@"
fi
# xvfb-run waits only a moment for its screen: go on when it answers
if [[ $(uname) == Linux ]]; then
  for _ in $(seq 60); do if import -window root miff:- > /dev/null 2>&1; then break; fi; sleep 0.5; done
fi
mkdir -p "$(dirname "$PICTURE")"
LOG=${PICTURE%.png}.log
WORK=$(mktemp -d)
sed -i.bak -E "s#https://github.com/[^\"]*/#http://127.0.0.1:$PORT/#" "$FILES/latest.json"
python3 -m http.server $PORT --bind 127.0.0.1 --directory "$FILES" > "${PICTURE%.png}-server.log" 2>&1 &
server=$!
trap 'kill $server 2> /dev/null || true; pkill -x "encore|AppRun" 2> /dev/null || true; rm -rf "$WORK"' EXIT

# The installed copy, marked so that the new one can be told apart
if [[ $(uname) == Darwin ]]; then
  tar -xzf "$FILES/$PACKAGE" -C "$WORK"
  touch "$WORK/Encore.app/before"
  program=$WORK/Encore.app/Contents/MacOS/encore
  replaced() { [[ -x $program && ! -e $WORK/Encore.app/before ]]; }
else
  program=$WORK/Encore.AppImage
  cp "$FILES/$PACKAGE" "$program"
  printf before >> "$program"
  chmod +x "$program"
  replaced() { [[ -x $program ]] && cmp -s "$FILES/$PACKAGE" "$program"; }
fi

ENCORE_TRY_UPDATE=http://127.0.0.1:$PORT/latest.json RUST_LOG=info "$program" > "$LOG" 2>&1 &
old=$!
updated=0
for _ in $(seq 90); do
  if replaced && ! kill -0 $old 2> /dev/null; then updated=1; break; fi
  sleep 1
done
if [[ $(uname) == Darwin ]]; then
  # The first start of a new app takes the system a while: until its window is there
  t0=$SECONDS
  for _ in $(seq 60); do
    windows=$(osascript -e 'tell application "System Events" to count windows of process "encore"' 2> /dev/null || echo 0)
    if [[ $windows != 0 ]]; then break; fi
    sleep 1
  done
  echo "$windows windows after $((SECONDS - t0)) s"
  if [[ $windows == 0 ]]; then updated=0; sample encore 3 -file "${PICTURE%.png}-sample.txt" > /dev/null || true; fi
fi
sleep 15
runs=0
# An AppImage's process is named after its AppRun
pgrep -x 'encore|AppRun' > /dev/null && runs=1
if [[ $(uname) == Darwin ]]; then
  screencapture -x "$PICTURE" || true
  codesign --verify --deep --strict "$WORK/Encore.app"
else
  import -window root "$PICTURE" || true
fi
grep -a 'updates' "$LOG" || head -c 6000 "$LOG"
if [[ $updated == 0 ]]; then echo "::error::$PACKAGE didn't take the old copy's place, the old copy is still running, or the new one has no window"; exit 1; fi
if [[ $runs == 0 ]]; then echo "::error::the updated Encore isn't running"; exit 1; fi
echo "updated, and the new copy is running"
