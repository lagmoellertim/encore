#!/usr/bin/env bash
# Takes an installed Encore through a whole update to the packages in a folder, on macOS and Linux (Windows: update.ps1).
#
# Usage: update.sh <direct|homebrew|flatpak> <from> <folder> <folder for pictures>
#   from     "0.5.0": the released 0.5.0, found in <folder>/old and driven by its keys as a person would. stand-in.sh ran.
#            "new": the packages' own version, which updates by itself (ENCORE_TRY_UPDATE)
#   folder   the packages, latest.json (announcing $ANNOUNCED) and what stand-in.sh left
# Env: VERSION (of the packages), ANNOUNCED
set -euo pipefail
HOW=$1 FROM=$2 FILES=$(cd "$3" && pwd) PICTURES=$4
ID=de.lagmoellertim.encore
mkdir -p "$PICTURES"
PICTURES=$(cd "$PICTURES" && pwd)
if [[ $(uname) == Linux && -z ${DISPLAY:-} ]]; then
  # The bus inside the screen: Flatpak's portal is started by the bus and starts Encore again
  exec xvfb-run -a -s '-screen 0 1920x1080x24' dbus-run-session -- "$0" "$HOW" "$FROM" "$FILES" "$PICTURES"
fi
# xvfb-run waits only a moment for its screen: go on when it answers
if [[ $(uname) == Linux ]]; then
  for _ in $(seq 60); do if import -window root miff:- > /dev/null 2>&1; then break; fi; sleep 0.5; done
fi
LOG=$PICTURES/encore.log
step=0
# The new AppImage's process is named after its AppRun
pids() { pgrep -x 'encore|AppRun' || true; }
fail() { echo "::error::$*"; picture failed; tail -c 5000 "$LOG" || true; tail -n 20 "$RUNNER_TEMP/release-page.log" || true; exit 1; }

if [[ $(uname) == Darwin ]]; then
  picture() { step=$((step + 1)); screencapture -x "$PICTURES/$step-$1.png" || true; }
  key() { case $1 in Return) c=36 ;; Next) c=121 ;; esac; osascript -e "tell application \"System Events\" to key code $c"; }
  running() { [[ -n $(pids) ]]; }
else
  openbox > /dev/null 2>&1 &
  picture() { step=$((step + 1)); import -window root "$PICTURES/$step-$1.png" || true; }
  key() { xdotool key "$1"; }
  running() { [[ -n $(pids) ]]; }
fi
# within <seconds> <command>...: until it succeeds
within() { local n=$1; shift; for _ in $(seq "$n"); do if "$@"; then return 0; fi; sleep 1; done; return 1; }

# Each way: the old copy installed, the update made available, and how to start and recognise it
case $HOW in
  direct)
    if [[ $(uname) == Darwin ]]; then
      APP=/Applications/Encore.app
      tar -xzf "$FILES/old/encore-0.5.0-macos-arm64.app.tar.gz" -C /Applications
      mkdir "$RUNNER_TEMP/wanted"
      tar -xzf "$FILES/encore-$VERSION-macos-arm64.app.tar.gz" -C "$RUNNER_TEMP/wanted"
      start() { "$APP/Contents/MacOS/encore"; }
      installed() { cmp -s "$RUNNER_TEMP/wanted/Encore.app/Contents/MacOS/encore" "$APP/Contents/MacOS/encore"; }
    else
      APP=$HOME/Encore.AppImage
      install -m755 "$FILES/old/encore-0.5.0-linux-x86_64.AppImage" "$APP"
      start() { "$APP"; }
      installed() { cmp -s "$FILES/encore-$VERSION-linux-x86_64.AppImage" "$APP"; }
    fi
    ;;
  homebrew)
    # A tap of this machine: the cask as published, then changed the way publish.yml changes it
    git -c init.defaultBranch=main init -q "$RUNNER_TEMP/tap"
    mkdir "$RUNNER_TEMP/tap/Casks"
    cask=$RUNNER_TEMP/tap/Casks/encore.rb
    cp "$FILES/old/encore.rb" "$cask"
    new=encore-$VERSION-macos-arm64.dmg
    sum=$(shasum -a 256 "$FILES/$new" | cut -d' ' -f1)
    commit() { git -C "$RUNNER_TEMP/tap" add -A; git -C "$RUNNER_TEMP/tap" -c user.name=test -c user.email=test@localhost commit -qm "$1"; }
    ours() { sed -i '' -E -e "s/^(  version )\"[^\"]*\"/\1\"$1\"/" -e "s/(arm: +)\"[0-9a-f]{64}\"/\1\"$sum\"/" -e "s#^  url .*#  url \"http://127.0.0.1:8123/$new\"#" "$cask"; }
    if [[ $FROM == new ]]; then ours "$VERSION"; else sed -i '' -E "s#^  url .*#  url \"http://127.0.0.1:8123/old/encore-0.5.0-macos-arm64.dmg\"#" "$cask"; fi
    commit old
    brew --version
    brew tap lagmoellertim/tap "file://$RUNNER_TEMP/tap"
    brew trust lagmoellertim/tap || true
    HOMEBREW_NO_AUTO_UPDATE=1 brew install --cask lagmoellertim/tap/encore
    brew list --cask --versions encore
    ours "$ANNOUNCED"
    commit new
    start() { /Applications/Encore.app/Contents/MacOS/encore; }
    installed() { brew list --cask --versions encore 2> /dev/null | grep -qF "$ANNOUNCED"; }
    ;;
  flatpak)
    REPO=$RUNNER_TEMP/repo
    ref=app/$ID/x86_64/master
    new=$FILES/encore-$VERSION-linux-x86_64.flatpak
    ostree --repo="$REPO" init --mode=archive-z2
    if [[ $FROM == new ]]; then old=$new; else old=$FILES/old/encore-0.5.0-linux-x86_64.flatpak; fi
    flatpak build-import-bundle "$REPO" "$old"
    flatpak build-update-repo --default-branch=master "$REPO"
    flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
    flatpak remote-add --user --no-gpg-verify encore "file://$REPO"
    flatpak install --user -y --noninteractive encore $ID
    before=$(flatpak info --user --show-commit $ID)
    if [[ $FROM == new ]]; then
      # The same content as a newer version of it
      flatpak build-commit-from --force --src-ref="$ref" --subject=newer "$REPO" "$ref"
    else
      flatpak build-import-bundle "$REPO" "$new"
    fi
    flatpak build-update-repo --default-branch=master "$REPO"
    wanted=$(ostree --repo="$REPO" rev-parse "$ref")
    echo "installed $before, the repository has $wanted"
    [[ $before != "$wanted" ]] || fail "the repository has nothing newer"
    flatpak permission-set flatpak updates $ID yes
    # A window without a compositor, and the stand-in's certificate
    flatpak override --user --socket=x11 $ID
    mkdir -p "$HOME/.var/app/$ID"
    if [[ -e $FILES/ca.crt ]]; then
      cp "$FILES/ca.crt" "$HOME/.var/app/$ID/ca.crt"
      flatpak override --user --env=SSL_CERT_FILE="$HOME/.var/app/$ID/ca.crt" $ID
    fi
    start() { flatpak run ${ENCORE_TRY_UPDATE:+--env=ENCORE_TRY_UPDATE=$ENCORE_TRY_UPDATE} --env=RUST_LOG=info $ID; }
    installed() { [[ $(flatpak info --user --show-commit $ID 2> /dev/null) == "$wanted" ]]; }
    ;;
esac

new_runs() { local p; for p in $(pids); do case " $old " in *" $p "*) ;; *) return 0 ;; esac; done; return 1; }
old_gone() { local p; for p in $old; do if kill -0 "$p" 2> /dev/null; then return 1; fi; done; }

if installed; then fail "the new version is there before the update"; fi
export RUST_LOG=info
if [[ $FROM == new ]]; then export ENCORE_TRY_UPDATE=http://127.0.0.1:8123/latest.json; fi
start > "$LOG" 2>&1 &
unset ENCORE_TRY_UPDATE
within 60 running || fail "Encore didn't start"
old=$(pids | sort | tr '\n' ' ')
if [[ $FROM != new ]]; then
  sleep 25
  picture menu
  key Return # an empty library: the menu starts on Settings
  sleep 5
  for _ in 1 2 3 4 5 6 7; do key Next; sleep 0.7; done
  sleep 1
  picture about
  key Return
  sleep 3
  picture card
  key Return
fi
within 400 installed || fail "the update wasn't installed"
echo "installed"
if [[ $FROM != new ]]; then
  sleep 12
  picture installed
  key Return # Restart to finish
  if [[ $HOW != flatpak ]]; then
    # 0.5.0 only quits here: its own quitting ends the process before Tauri starts it again. The person opens it.
    within 30 old_gone || fail "0.5.0 didn't quit"
    sleep 5
    if new_runs; then
      echo "0.5.0 started the new version itself"
    elif [[ $(uname) == Darwin ]]; then
      open /Applications/Encore.app
    else
      start > "$PICTURES/new.log" 2>&1 &
    fi
  fi
fi
within 60 new_runs || fail "the new version wasn't started"
within 30 old_gone || fail "the old version is still running"
if [[ $(uname) == Darwin ]]; then
  # The first start of a new app takes the system a while
  window() { [[ $(osascript -e 'tell application "System Events" to count windows of process "encore"' 2> /dev/null || echo 0) != 0 ]]; }
  t0=$SECONDS
  within 90 window || { sample encore 3 -file "$PICTURES/sample.txt" > /dev/null || true; fail "the new version has no window"; }
  echo "its window came after $((SECONDS - t0)) s"
fi
sleep 15
picture new
new_runs || fail "the new version ended by itself"
if [[ $HOW == flatpak ]]; then flatpak ps --columns=application,commit,runtime; fi
if [[ $(uname) == Darwin ]]; then codesign --verify --deep --strict /Applications/Encore.app; fi
grep -a updates "$LOG" || true
echo "updated from $FROM ($HOW), and the new version runs"
pkill -x 'encore|AppRun' || true

# The updated copy is used for an evening, and removed. The Flatpak sees no /tmp of ours, and only writes pictures to
# what is the folder for temporary files in there.
sleep 2
case $HOW in
  flatpak) copy=(--work "$RUNNER_TEMP" --encore flatpak --encore-arg=run "--encore-arg=--filesystem=$RUNNER_TEMP" "--encore-arg=--env=TMPDIR=$RUNNER_TEMP" "--encore-arg=$ID") ;;
  *) if [[ $(uname) == Darwin ]]; then copy=(--encore /Applications/Encore.app/Contents/MacOS/encore); else copy=(--encore "$APP"); fi ;;
esac
uv run --project tests/app pytest tests/app --slow --out "$PICTURES/evening" --expect-version "$VERSION" "${copy[@]}"
case $HOW in
  homebrew)
    HOMEBREW_NO_AUTO_UPDATE=1 brew uninstall --cask encore
    [[ ! -e /Applications/Encore.app ]] || fail "Homebrew left the app behind"
    ;;
  flatpak)
    flatpak uninstall --user -y --noninteractive $ID
    if flatpak info --user $ID > /dev/null 2>&1; then fail "Flatpak left the app behind"; fi
    ;;
esac
