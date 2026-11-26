# Contributing to Encore

Thanks for helping out! For anything bigger than a small fix, please open an issue first to discuss the change you
have in mind, so no work gets lost.

## Development Setup

1. Install **Rust** (the version and components in `rust-toolchain.toml` are picked up automatically by `rustup`).
2. Install **Node.js** 22.18 or newer and enable `pnpm` via Corepack:
   ```sh
   corepack enable
   ```
3. On Linux, install the system packages required by Tauri and audio/udev:
   ```sh
   sudo apt-get install -y libwebkit2gtk-4.1-dev build-essential curl wget file libssl-dev libayatana-appindicator3-dev librsvg2-dev libasound2-dev libudev-dev libfuse2
   ```
4. Install JavaScript dependencies:
   ```sh
   pnpm install
   ```

## Checks Before Opening a Pull Request

CI runs the following checks on every push and pull request to `main`:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
pnpm typecheck
pnpm lint
pnpm format:check
pnpm test:unit
pnpm --filter encore-desktop build
```

You can also run the full local verification suite (including end-to-end WebDriver tests):

```sh
pnpm verify
```

## Commit Messages

Use Conventional Commits, for example:

- `feat(sing): ...`
- `fix(audio): ...`
- `refactor(store): ...`
- `docs(readme): ...`
- `test(core): ...`
- `chore(ci): ...`

## Generated Files

Do not edit generated files by hand. Regenerate them with their commands instead:

- **TypeScript IPC bindings** (`apps/desktop/src/ipc/bindings.ts`, `apps/desktop/src/ipc/debug_bindings.ts`):
  ```sh
  pnpm bindings
  ```
- **Plugin protocol OpenRPC document** (`sdk/plugin-protocol.openrpc.json`):
  ```sh
  pnpm plugin-protocol
  ```
- **Design tokens CSS** (`apps/desktop/src/design-system/tokens.css`):
  ```sh
  pnpm tokens
  ```
