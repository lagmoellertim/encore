# Justfile for Encore (Party Karaoke for a TV)
# Run `just` to see all available commands.

set dotenv-load := false

# List all available recipes
default:
    @just --list --unsorted

# ==============================================================================
# Development & Running
# ==============================================================================

# Run the native desktop application with current build (ideal when editing Rust)
run:
    cargo run --bin encore

# Build the frontend first, then run the desktop application (ideal when editing React UI)
build-and-run: build-frontend
    cargo run --bin encore

alias run-all := build-and-run

# Run Vite dev server for the prototype workbench at http://localhost:5173
dev-frontend:
    pnpm --filter encore-desktop dev

# Run Tauri CLI commands (e.g. `just tauri info`)
tauri *args:
    pnpm --filter encore-desktop tauri {{args}}

# ==============================================================================
# Verification & Testing
# ==============================================================================

# Run the full master verification suite (tests, builds, bindings, harness, e2e)
verify:
    node scripts/verify.ts

# Run all Rust workspace tests
test:
    cargo test --workspace

# Run Rust tests for a specific crate (e.g. `just test-pkg encore-core`)
test-pkg crate:
    cargo test -p {{crate}}

# Fast type-check and compilation check for the whole Rust workspace
check:
    cargo check --workspace

# Run native desktop WebdriverIO end-to-end tests
test-e2e:
    node scripts/test-tauri-ui.ts

# Run the dev harness self-test (exercises app lifecycle, screenshot, and IPC)
selftest:
    node tools/dev-harness/selftest.ts

# Run the E2E smoke walk with dual fake mics and live pitch tracking
smokewalk:
    node tools/dev-harness/smokewalk.ts

# Check that screens maintain TV focus rules, glyphs, and responsiveness
screen-rules screen="":
    node tools/dev-harness/test-screen-rules.ts {{screen}}

# Check production release bundle to ensure debug commands are stripped
check-release:
    node scripts/check-release.ts

# ==============================================================================
# Code Generation & Builds
# ==============================================================================

# Build production frontend and compile release binary
build:
    pnpm --filter encore-desktop build
    cargo build --release

# Build distributable bundle(s) and installer(s) (e.g. `just bundle`, `just bundle -b dmg`, `just bundle -t universal-apple-darwin`)
bundle *args:
    pnpm --filter encore-desktop tauri build {{args}}


# Build the macOS app and pack it into the branded DMG at target/Encore.dmg (needs `pip install dmgbuild`)
dmg:
    pnpm --filter encore-desktop tauri build --bundles app
    packaging/macos/make-dmg.sh target/release/bundle/macos/Encore.app target/Encore.dmg

# Build the frontend bundle with TypeScript checking
build-frontend:
    pnpm --filter encore-desktop build

# Re-export Specta TypeScript IPC bindings from Rust to `apps/desktop/src/ipc/`
bindings:
    cargo run --bin export_bindings

# Regenerate design system tokens from `apps/desktop/src/design-system/tokens.json`
tokens:
    pnpm --filter encore-desktop tokens

# ==============================================================================
# Screenshots & Dev Harness Tools
# ==============================================================================

# Capture layout and screenshot evidence for a screen (e.g. `just capture sing`)
capture screen="":
    node tools/dev-harness/capture.ts {{screen}}

# Capture pinned workbench frames (e.g. `just capture-workbench sing`)
capture-workbench screen="":
    node tools/dev-harness/capture.ts --workbench {{screen}}

# ==============================================================================
# Maintenance & Cache Cleanup
# ==============================================================================

# Prune old cargo build artifacts to keep target/ under limit
prune:
    node scripts/prune-target.ts

# Force-prune dev build artifacts immediately
prune-force:
    node scripts/prune-target.ts --force

# Deep clean target build directories across all worktrees
clean:
    node scripts/clean-targets.ts

# ==============================================================================
# Task Tracking (beads)
# ==============================================================================

# Show tasks ready to be worked on
ready:
    bd ready

# List active tickets
tickets:
    bd list
