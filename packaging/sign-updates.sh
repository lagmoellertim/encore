#!/usr/bin/env bash
# Signs the packages that update themselves, writing <file>.sig next to each. Installed copies only take an
# update signed with this key, the Tauri versions (0.2 to 0.5) too: both keys and signatures are minisign's,
# wrapped in base64 the way Tauri's updater expects.
#
# Usage: sign-updates.sh <file>...
# Env:   UPDATE_KEY, UPDATE_KEY_PASSWORD  the private key (GitHub's secrets TAURI_SIGNING_PRIVATE_KEY…)
# Needs minisign.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
(umask 077 && printf '%s' "$UPDATE_KEY" | base64 -d > "$WORK/key")
base64 -d < "$HERE/update-key.pub" > "$WORK/key.pub"
for file in "$@"; do
  name=$(basename "$file")
  printf '%s\n' "$UPDATE_KEY_PASSWORD" | minisign -S -s "$WORK/key" -m "$file" -x "$WORK/sig" \
    -c 'signature from encore' -t "$(printf 'timestamp:%s\tfile:%s' "$(date +%s)" "$name")" > /dev/null
  minisign -V -q -p "$WORK/key.pub" -m "$file" -x "$WORK/sig"
  base64 < "$WORK/sig" | tr -d '\n' > "$file.sig"
  rm "$WORK/sig"
  echo "signed $name"
done
