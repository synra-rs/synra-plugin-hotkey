# Plugin development

## Development

Rust is pinned in `rust-toolchain.toml`. The SDK Git revision in `Cargo.toml` and author CLI
revision in `.github/workflows/checks.yml` must agree, with a committed `Cargo.lock`.
Install the CLI directly from that Git revision; no sibling checkout is required.

The UI uses `@synra/theme` from a separate `../synra-js` checkout. Use the revision listed
in `.github/workflows/checks.yml` and build the theme before installing this plugin's
JavaScript dependencies:

```sh
pnpm --dir ../synra-js install --frozen-lockfile
pnpm --dir ../synra-js --filter @synra/theme build
```

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo clippy --locked --target wasm32-unknown-unknown -- -D warnings
cargo install synra-plugin-cli --git https://github.com/synra-rs/synra-core.git --rev e9c2910b16e0012602772bd0df7477dd41b34c70 --locked
pnpm install --frozen-lockfile
pnpm run lint
pnpm run check
pnpm test
synra-plugin build
synra-plugin verify --dir dist
git diff --exit-code -- Cargo.lock
```

The CLI converts the SDK-generated module to a real component and verifies its binary ABI
and manifest. `plugin.wasm` and Cargo output are ignored. CI checks development artifacts
without releasing or publishing packages.

## Hotkey contract

- The phone invokes `hotkey.execute` with an explicitly selected target device, its platform and a
  built-in shortcut ID. The action never accepts an arbitrary key chord.
- The plugin sends the shortcut ID over `_plugin.@synra-plugin/hotkey.execute` and the computer
  maps that ID to its fixed platform chord before calling `platform:simulate-keys`.
- The phone accepts a reply only for a pending request and the selected device. It stores the first
  result before emitting `_plugin.@synra-plugin/hotkey.ready` locally. This notification carries only
  a request ID. The page consumes the result through `hotkey.take-response` and makes one recovery
  read if a notification is missed. A timeout never repeats the shortcut.
- Every request is bounded by a validated device ID, request ID and shortcut ID. Unknown IDs are
  rejected before any host call.
- The plugin grant and the desktop host's separate `simulate_keys` policy are both required. A
  `SimulateKeysNotGranted` response is surfaced as a settings instruction instead of being shown as
  a generic transport failure.
- Native key simulation, device delivery and permission prompts require acceptance on a real
  Synra phone and computer; unit tests and `synra-plugin verify` cover different layers.

## UI verification

The Vue tests cover shortcut labels and Carbon icons, fixed action IDs and target platform,
target decoding, column switching and moving shortcuts with keyboard-accessible buttons. The UI
keeps fixed shortcut definitions and persists only column count and order. Exercise the drag
handles on a touch device as part of acceptance.

See the [Hotkey design documents](./ai-docs/design-docs) and the [official plugin contract](https://github.com/synra-rs/design-docs/blob/main/29-official-plugins.md).
