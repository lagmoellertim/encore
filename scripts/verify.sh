#!/usr/bin/env bash
set -euo pipefail

# AuraKaraoke Verification Script
# Validates both Rust backend/DSP crates and React/Vite desktop frontend

echo "===> [1/2] Running Rust Workspace Tests..."
cargo test --workspace

echo "===> [2/2] Building Desktop App (TypeScript + Vite)..."
npm --prefix apps/desktop run build

echo "===> All verification checks PASSED!"
