#!/usr/bin/env bash
# Starts a packaged Encore, checks that it's still running after a while and takes a picture of the screen.
# For CI: the pipeline runs it on what it built.
#
# Usage: try-start.sh <picture.png> <program> [argument]...
# Env:   TRY_SECONDS  how long to wait before the picture (default 20)
set -euo pipefail
PICTURE=$1
shift
mkdir -p "$(dirname "$PICTURE")"
if [[ $(uname) == Linux && -z ${DISPLAY:-} ]]; then
  exec xvfb-run -a -s '-noreset -screen 0 1280x720x24' "$0" "$PICTURE" "$@"
fi
# xvfb-run waits only a moment for its screen: go on when it answers
if [[ $(uname) == Linux ]]; then
  for _ in $(seq 60); do if import -window root miff:- > /dev/null 2>&1; then break; fi; sleep 0.5; done
fi
LOG=${PICTURE%.png}.log
RUST_LOG=info "$@" > "$LOG" 2>&1 &
pid=$!
sleep "${TRY_SECONDS:-20}"
running=1
kill -0 $pid 2> /dev/null || running=0
if [[ $(uname) == Darwin ]]; then screencapture -x "$PICTURE" || true; else import -window root "$PICTURE" || true; fi
kill $pid 2> /dev/null || true
wait $pid 2> /dev/null || true
head -c 6000 "$LOG"
if [[ $running == 0 ]]; then echo "::error::$1 ended by itself"; exit 1; fi
