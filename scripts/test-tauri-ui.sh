#!/usr/bin/env bash
set -euo pipefail

# AuraKaraoke Native Desktop E2E Test Runner
# Officially driving the compiled native desktop binary via Tauri's embedded WebDriver on macOS WebKit

echo "===> [Native Desktop Test] Ensuring native desktop binary is compiled..."
cargo build --bin aura-karaoke

echo "===> [Native Desktop Test] Ensuring test song library fixtures are generated..."
npx tsx tools/dev-harness/test-library.ts

echo "===> [Native Desktop Test] Running official Tauri WebDriver test suite (WebdriverIO + macOS WebKit)..."
AURA_LIBRARY_DIR="${AURA_LIBRARY_DIR:-./target/test-songs}" AURA_MUTE="${AURA_MUTE:-1}" npx wdio run wdio.conf.ts

echo "===> Native Tauri Desktop Application Test PASSED!"
