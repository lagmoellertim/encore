#!/usr/bin/env bash
set -euo pipefail

# AuraKaraoke Verification Script
# Validates both Rust backend/DSP crates and React/Vite desktop frontend

echo "===> [1/3] Running Rust Workspace Tests..."
cargo test --workspace

echo "===> [2/3] Building Desktop App (TypeScript + Vite)..."
npm --prefix apps/desktop run build

echo "===> [3/3] Testing Full Application UI via Playwright & DevTools..."
./scripts/test-tauri-ui.sh

echo "===> All verification checks PASSED!"
