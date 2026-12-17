# Plugin development

Use the pinned Rust toolchain and commit `Cargo.lock`. The SDK and CLI share the reviewed
[Core revision](https://github.com/synra-rs/synra-core/commit/d5b620937b511ee54af12a5117c8e1c3cd8e328a).

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo clippy --locked --target wasm32-unknown-unknown -- -D warnings
cargo +1.88.0 check --locked --all-targets
cargo +1.88.0 check --locked --target wasm32-unknown-unknown
cargo install synra-plugin-cli --git https://github.com/synra-rs/synra-core.git --rev d5b620937b511ee54af12a5117c8e1c3cd8e328a --locked
synra-plugin build
synra-plugin verify --dir dist
synra-plugin pack --dir dist --out dist/hotkey.synra
```

The CLI encodes the Rust module into a component. The local archive contains the manifest and
component. Keep temporary credentials outside the package. The local test build is unsigned.
CI verifies the real binary, import declarations and archive construction.

## Boundaries

- `src/guest.rs` exports one stateful component. `src/page.rs` owns the current page ID and revision. All user actions enter through declared native bindings.
- `src/board.rs` owns selection and one pending slot per shortcut. Register the request before queueing it. Replace the schedule with all remaining deadlines after an interaction.
- `src/board/render.rs` emits standard controls. Only `src/layout.rs` accesses persisted preferences.
- `src/events.rs` checks sender, payload and correlation. The receiver uses its own activation platform to look up a fixed chord in `src/shortcuts.rs`.
- `src/receiver.rs` keeps at most 256 results for 60 seconds per live instance. A matching retry returns the recorded decision. A conflicting ID is refused. Full capacity rejects new requests until space expires. There is no durable exactly-once guarantee after restart.

## Desktop acceptance

Run `.\scripts\hotkey.ps1` from a sibling [native app](https://github.com/synra-rs/synra) checkout with the same Core revision. Use `-HostOnly` to skip the GPUI window. The tests pair two disposable hosts, load two real instances and replace keyboard effects with a recorder. Never connect the recorder to a production input API.
