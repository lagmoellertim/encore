#!/usr/bin/env bash
set -euo pipefail

# AuraKaraoke Verification Script
# Validates both Rust backend/DSP crates and React/Vite desktop frontend

if command -v sccache >/dev/null 2>&1; then
    export RUSTC_WRAPPER=sccache
    export SCCACHE_CACHE_SIZE="${SCCACHE_CACHE_SIZE:-30G}"
fi

echo "===> [1/4] Running Rust Workspace Tests..."
cargo test --workspace

echo "===> [2/4] Building Desktop App (TypeScript + Vite)..."
pnpm --filter aura-desktop build
if grep -q -E "debug_inject_pitch|debug_state|Live Pitch Telemetry|Captured Twitches|Live Oscilloscope" apps/desktop/dist/assets/*.js; then
    echo "ERROR: Debug tools leaked into production frontend bundle!"
    exit 1
fi
if [ -f "target/release/aura-karaoke" ]; then
    if strings target/release/aura-karaoke | grep -E "debug_inject_pitch|debug_state" > /dev/null; then
        echo "ERROR: Debug commands found in release binary!"
        exit 1
    fi
fi

echo "===> [3/4] Running Dev Harness Self-Test..."
node tools/dev-harness/selftest.ts

echo "===> [4/4] Testing Full Application UI via WebDriver..."
./scripts/test-tauri-ui.sh

echo "===> All verification checks PASSED!"
