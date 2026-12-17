# Contributing to Encore

Thanks for helping out! For anything bigger than a small fix, please open an issue first to discuss the change you
have in mind, so no work gets lost.

## Development Setup

1. Install **Rust** (the version and components in `rust-toolchain.toml` are picked up automatically by `rustup`).
2. Install **Node.js** 22.18 or newer and enable `pnpm` via Corepack:
   ```sh
   corepack enable
   ```
3. Install [**just**](https://just.systems/man/en/packages.html), the command runner every build, check and test goes
   through (for example `brew install just`, `cargo install just` or `winget install Casey.Just`).
4. On Linux, install the system packages required by Tauri and audio/udev:
   ```sh
   sudo apt-get install -y libwebkit2gtk-4.1-dev build-essential curl wget file libssl-dev libayatana-appindicator3-dev librsvg2-dev libasound2-dev libpipewire-0.3-dev libclang-dev libudev-dev libfuse2
   ```
5. Install JavaScript dependencies:
   ```sh
   just install
   ```

Run `just` on its own to list every recipe.

## Checks Before Opening a Pull Request

CI runs these checks on every push and pull request to `main`. Run all of them locally with:

```sh
just ci
```

`just format` fixes the formatting, and `just lint-fix` fixes what ESLint can.

You can also run the full local verification suite, which also runs the app test suites in `tests/` against the real
app (headless and muted):

```sh
just verify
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
  just bindings
  ```
- **Plugin protocol OpenRPC document** (`protocol/plugin-protocol.openrpc.json`):
  ```sh
  just plugin-protocol
  ```
