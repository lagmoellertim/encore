# Encore's build tool. Run `just` to list every recipe.

set dotenv-load := false
set windows-shell := ["powershell.exe", "-NoLogo", "-Command"]

# The globs Prettier formats.
prettier_files := '"**/*.{ts,tsx,js,mjs,css,json,md}"'

# List all recipes
default:
    @just --list --unsorted

# ==============================================================================
# Setup & running
# ==============================================================================

# Install the JavaScript dependencies
install:
    pnpm install

# Run the desktop app with the current frontend build (ideal when editing Rust)
run:
    cargo run --bin encore

# Build the frontend, then run the desktop app (ideal when editing the UI)
build-and-run: build-frontend run

alias launch := build-and-run

# Run the Vite dev server at http://localhost:5173
dev-frontend:
    pnpm --filter encore-desktop exec vite

# Run a Tauri CLI command (e.g. `just tauri info`)
tauri *args:
    pnpm --filter encore-desktop exec tauri {{ args }}

# ==============================================================================
# Checks (`just ci` runs what CI runs)
# ==============================================================================

# Run every check CI runs
ci: format-check clippy test typecheck lint build-frontend

# Fast compile check of the Rust workspace
check:
    cargo check --workspace

# Type-check the frontend and the Node scripts
typecheck:
    pnpm exec tsc -p apps/desktop/tsconfig.json --noEmit
    pnpm exec tsc -p tsconfig.node.json --noEmit

# Lint the TypeScript code with ESLint
lint:
    pnpm exec eslint .

# Fix what ESLint can fix on its own
lint-fix:
    pnpm exec eslint . --fix

# Lint the Rust code with Clippy, warnings as errors
clippy:
    cargo clippy --workspace --all-targets -- -D warnings

# Format all Rust and web files
format:
    cargo fmt --all
    pnpm exec prettier --write {{ prettier_files }}

# Check the formatting of all Rust and web files
format-check: format-check-rust format-check-web

# Check the formatting of the Rust code
format-check-rust:
    cargo fmt --all --check

# Check the formatting of the web files with Prettier
format-check-web:
    pnpm exec prettier --check {{ prettier_files }}

# ==============================================================================
# Tests
# ==============================================================================

# Run the Rust tests and the frontend unit tests
test: test-rust test-unit

# Run all Rust workspace tests
test-rust:
    cargo test --workspace

# Run the Rust tests of one crate (e.g. `just test-pkg encore-core`)
test-pkg crate:
    cargo test -p {{ crate }}

# Run the frontend unit tests (`*.test.ts` under apps/desktop/src)
test-unit:
    node apps/desktop/scripts/test-unit.ts

# Run the full verification suite: tests, bindings, builds, harness and end-to-end tests
verify:
    node scripts/verify.ts

# Run the native WebdriverIO end-to-end test
test-e2e:
    node scripts/test-tauri-ui.ts

# Check the release build strips every debug command and tool
check-release:
    node scripts/check-release.ts

# ==============================================================================
# Dev harness (WebDriver tests against the running app)
# ==============================================================================

# Run the harness self-test (app lifecycle, screenshots and IPC)
selftest:
    node tools/dev-harness/selftest.ts

# Run the smoke walk with two fake mics and live pitch tracking
smokewalk:
    node tools/dev-harness/smokewalk.ts

# Check screens keep the shared TV rules (e.g. `just screen-rules library`)
screen-rules screen="":
    node tools/dev-harness/test-screen-rules.ts {{ screen }}

# Run one harness suite from tools/dev-harness/test-<suite>.ts (e.g. `just harness plugins`)
harness suite *args:
    node tools/dev-harness/test-{{ suite }}.ts {{ args }}

# Capture layout and screenshots of a screen (e.g. `just capture sing`)
capture *args:
    node tools/dev-harness/capture.ts {{ args }}

# ==============================================================================
# Builds & code generation
# ==============================================================================

# Type-check and build the production frontend
build-frontend:
    pnpm --filter encore-desktop exec tsc
    pnpm --filter encore-desktop exec vite build

# Build the production frontend and the release binary
build: build-frontend
    cargo build --release

# Build installers (e.g. `just bundle`, `just bundle -b dmg`, `just bundle -t universal-apple-darwin`)
bundle *args:
    pnpm --filter encore-desktop exec tauri build {{ args }}

# Build the macOS app and pack it into the branded DMG at target/Encore.dmg (needs `pip install dmgbuild`)
dmg:
    pnpm --filter encore-desktop exec tauri build --bundles app
    packaging/macos/make-dmg.sh target/release/bundle/macos/Encore.app target/Encore.dmg

# Build the Flatpak bundle (Linux)
flatpak:
    node scripts/build-flatpak.ts

# Regenerate the TypeScript IPC bindings in apps/desktop/src/ipc/
bindings:
    cargo run --bin export_bindings

# Regenerate the plugin protocol document protocol/plugin-protocol.openrpc.json
plugin-protocol:
    cargo run --bin export_plugin_protocol

# ==============================================================================
# Maintenance
# ==============================================================================

# Prune old build artifacts to keep target/ under its size limit
prune:
    node scripts/prune-target.ts

# Prune dev build artifacts right away
prune-force:
    node scripts/prune-target.ts --force
