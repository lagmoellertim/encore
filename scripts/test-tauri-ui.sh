#!/usr/bin/env bash
set -euo pipefail

# AuraKaraoke Native Desktop E2E Test Runner
# Officially driving the compiled native desktop binary via Tauri's embedded WebDriver on macOS WebKit

if command -v sccache >/dev/null 2>&1; then
    export RUSTC_WRAPPER=sccache
    export SCCACHE_CACHE_SIZE="${SCCACHE_CACHE_SIZE:-30G}"
fi

# Dynamically allocate an isolated WebDriver port to allow concurrent test runs across worktrees
if [ -z "${TAURI_WEBDRIVER_PORT:-}" ]; then
    export TAURI_WEBDRIVER_PORT="$(node -e 'const s=require("net").createServer();s.listen(0,"127.0.0.1",()=>{console.log(s.address().port);s.close();})')"
fi

echo "===> [Native Desktop Test] Ensuring native desktop binary is compiled..."
cargo build --bin aura-karaoke

echo "===> [Native Desktop Test] Ensuring test song library fixtures are generated..."
node tools/dev-harness/test-library.ts

echo "===> [Native Desktop Test] Running official Tauri WebDriver test suite (WebdriverIO + macOS WebKit on port $TAURI_WEBDRIVER_PORT)..."
AURA_LIBRARY_DIR="${AURA_LIBRARY_DIR:-./target/test-songs}" AURA_MUTE="${AURA_MUTE:-1}" pnpm exec wdio run wdio.conf.ts

echo "===> Native Tauri Desktop Application Test PASSED!"
