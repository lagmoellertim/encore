#!/usr/bin/env bash
# Runs a command on a virtual screen, for CI on Linux.
#
# Usage: virtual-screen.sh <command> [argument]...
# Xvfb itself, not xvfb-run: that one goes on after a moment, whether the screen is there or not. Without -noreset the
# screen starts anew whenever its last program leaves, and turns away one that comes just then.
set -euo pipefail
ready=$(mktemp -d)/number
mkfifo "$ready"
Xvfb -displayfd 3 -noreset -nolisten tcp -screen 0 1280x720x24 3> "$ready" &
trap 'kill $! 2> /dev/null || true' EXIT
read -r number < "$ready"
DISPLAY=:$number "$@"
