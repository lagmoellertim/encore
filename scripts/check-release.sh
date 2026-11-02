#!/usr/bin/env bash
set -euo pipefail

# AuraKaraoke Release Build Check (Phase 0.12)
# Verifies that release builds contain no debug tooling (HUD, debug commands)
# and that debug builds retain them.

if command -v sccache >/dev/null 2>&1; then
    export RUSTC_WRAPPER=sccache
    export SCCACHE_CACHE_SIZE="${SCCACHE_CACHE_SIZE:-30G}"
fi

echo "===> [1/4] Building Frontend for Production..."
pnpm --filter aura-desktop build

echo "===> [2/4] Verifying Frontend Production Bundle has No Debug Tools..."
if grep -q -E "debug_inject_pitch|debug_state|Live Pitch Telemetry|Captured Twitches|Live Oscilloscope" apps/desktop/dist/assets/*.js; then
    echo "ERROR: Debug tools leaked into production frontend bundle!"
    exit 1
fi

echo "===> [3/4] Verifying Release Binary has No Debug Commands..."
cargo build --release --bin aura-karaoke
if strings target/release/aura-karaoke | grep -E "debug_inject_pitch|debug_state" > /dev/null; then
    echo "ERROR: Debug commands found in release binary!"
    exit 1
fi

echo "===> [4/4] Verifying Debug Binary has Debug Commands..."
cargo build --bin aura-karaoke
if ! (strings target/debug/aura-karaoke | grep -E "debug_inject_pitch|debug_state" > /dev/null); then
    echo "ERROR: Debug commands missing from debug binary!"
    exit 1
fi

echo "===> All release checks PASSED!"
