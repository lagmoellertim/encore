#!/usr/bin/env bash
set -euo pipefail

# AuraKaraoke Full Application UI Test Runner
# Verifies the full application with DevTools and tests via Playwright

echo "===> [UI Test] Checking application state..."

# 1. Ensure Vite dev server is running on port 5173
if ! nc -z localhost 5173 >/dev/null 2>&1; then
  echo "===> Starting Vite dev server in background..."
  npm --prefix apps/desktop run dev >/dev/null 2>&1 &
  VITE_PID=$!
  trap 'kill $VITE_PID >/dev/null 2>&1 || true' EXIT
  
  # Wait for port 5173 to become active
  for i in $(seq 1 30); do
    if nc -z localhost 5173 >/dev/null 2>&1; then
      break
    fi
    sleep 0.5
  done
fi

# 2. Check if native Tauri desktop binary is running
if ! pgrep -f "target/(debug|release)/aura-karaoke" >/dev/null 2>&1; then
  echo "===> Native Tauri binary is not currently running. Launching Tauri with DevTools..."
  # Start Tauri application in background
  cargo run --bin aura-karaoke >/dev/null 2>&1 &
  TAURI_PID=$!
  sleep 4
fi

# 3. Run automated UI interaction suite via Playwright
echo "===> Running automated Playwright UI navigation & error check..."
node scripts/test-tauri-ui.mjs

echo "===> Full Application UI Test PASSED!"
