# Encore's build tool. Run `just` to list every recipe.

set dotenv-load := false
set windows-shell := ["powershell.exe", "-NoLogo", "-Command"]

# The files Prettier formats.
prettier_files := '"**/*.{ts,tsx,js,mjs,css,json,md}"'

# List all recipes
[private]
default:
    @just --list --unsorted

# ==============================================================================
# Run
# ==============================================================================

# Install the JavaScript dependencies
[group('run')]
install:
    pnpm install

# Build the frontend and run the app (debug build)
[group('run')]
run: onnxruntime build-frontend
    cargo run --bin encore

# Download and unpack Encore's ONNX Runtime for this computer (or `just onnxruntime --target <triple>`)
[group('run')]
onnxruntime *args:
    node scripts/onnxruntime.ts {{ args }}

# Run a Tauri CLI command (e.g. `just tauri info`)
[group('run')]
tauri *args:
    pnpm --filter encore-desktop exec tauri {{ args }}

# ==============================================================================
# Check
# ==============================================================================

# Run every check CI runs
[group('check')]
ci: format-check lint clippy typecheck check-view-purity test build-frontend

# Format all Rust and web files
[group('check')]
format:
    cargo fmt --all
    pnpm exec prettier --write {{ prettier_files }}

# Check the formatting of all Rust and web files
[group('check')]
format-check: format-check-rust format-check-web

# Check the formatting of the Rust code
[group('check')]
format-check-rust:
    cargo fmt --all --check

# Check the formatting of the web files
[group('check')]
format-check-web:
    pnpm exec prettier --check {{ prettier_files }}

# Lint the TypeScript code with ESLint
[group('check')]
lint:
    pnpm exec eslint .

# Fix what ESLint can fix on its own
[group('check')]
lint-fix:
    pnpm exec eslint . --fix

# Lint the Rust code with Clippy, warnings as errors
[group('check')]
clippy: onnxruntime
    cargo clippy --workspace --all-targets -- -D warnings

# Type-check the frontend and the Node scripts
[group('check')]
typecheck:
    pnpm exec tsc -p apps/desktop/tsconfig.json --noEmit
    pnpm exec tsc -p tsconfig.node.json --noEmit

# Check that Views never import IPC, services, shell or audio code
[group('check')]
check-view-purity:
    node scripts/check-view-purity.ts

# Check the release build strips every debug command and tool
[group('check')]
check-release: onnxruntime
    node scripts/check-release.ts

# ==============================================================================
# Test
# ==============================================================================

# Run the Rust and frontend tests
[group('test')]
test: test-rust test-frontend

# Run the Rust tests, or one crate's (e.g. `just test-rust encore-core`)
[group('test')]
test-rust crate="": onnxruntime
    cargo test {{ if crate == "" { "--workspace" } else { "-p " + crate } }}

# Run the frontend unit tests (`*.test.ts` under apps/desktop/src)
[group('test')]
test-frontend:
    node apps/desktop/scripts/test-unit.ts

# Run one app test suite from tests/ against the real app (e.g. `just test-app smokewalk`)
[group('test')]
test-app suite *args:
    node tests/{{ suite }}.ts {{ args }}

# Run everything: all checks and tests, bindings freshness, release leak checks and the app test suites
[group('test')]
verify:
    node scripts/verify.ts

# Capture layout measurements and screenshots of a screen (e.g. `just capture sing`)
[group('test')]
capture *args:
    node tools/dev-harness/capture.ts {{ args }}

# ==============================================================================
# Build
# ==============================================================================

# Type-check and build the production frontend
[group('build')]
build-frontend:
    pnpm --filter encore-desktop exec tsc
    pnpm --filter encore-desktop exec vite build

# Build the production frontend and the release binary
[group('build')]
build: onnxruntime build-frontend
    cargo build --release

# Build installers (e.g. `just bundle`, `just bundle -b dmg`, `just bundle -t universal-apple-darwin`)
[group('build')]
bundle *args: onnxruntime
    pnpm --filter encore-desktop exec tauri build {{ args }}

# Build the macOS app and pack it into the branded DMG at target/Encore.dmg (needs `pip install dmgbuild`)
[group('build')]
dmg: onnxruntime
    pnpm --filter encore-desktop exec tauri build --bundles app
    packaging/macos/make-dmg.sh target/release/bundle/macos/Encore.app target/Encore.dmg

# Build the Flatpak bundle (Linux)
[group('build')]
flatpak: onnxruntime
    node scripts/build-flatpak.ts

# Regenerate the TypeScript IPC bindings in apps/desktop/src/ipc/
[group('build')]
bindings: onnxruntime
    cargo run --bin export_bindings

# Regenerate the licence list Settings › About › Licences shows (apps/desktop/src-tauri/about/licences.json)
[group('build')]
licences:
    cargo fetch --locked
    node scripts/licences.ts

# Regenerate the plugin protocol document protocol/plugin-protocol.openrpc.json
[group('build')]
plugin-protocol: onnxruntime
    cargo run --bin export_plugin_protocol

# Delete old build artifacts once target/ is over its size limit (`just prune --force` deletes them now)
[group('build')]
prune *args:
    node scripts/prune-target.ts {{ args }}
