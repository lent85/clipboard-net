# Agent instructions

## Repository map

- `crates/clipnet-core/src/` holds the shared Rust engine. Start with `engine.rs` for sync policy, `clipboard/` for OS backends, `discovery.rs` and `transport/` for connections, and `history.rs` and `transfer.rs` for storage and files.
- `crates/clipnet-hub/src/` contains the Axum Hub and Relay (`lib.rs`), standalone CLI (`main.rs`) and desktop adapter (`embedded.rs`). The standalone Hub disables the core `client` feature. Keep its separate check below because workspace builds can unify features.
- Tauri starts in `src-tauri/src/lib.rs`. Match `commands.rs` and the handler registrations to `src/api.ts`, Rust payloads to `src/types.ts`, and `clipnet://` events to listeners in `src/App.tsx`. Views live in `src/components/`. The engine and tray can outlive the WebView (`main_window.rs`).
- Slint runs independently in `crates/clipnet-slint/`. Follow `ui/history.slint` callbacks through `src/desktop.rs` and `src/jobs.rs`. Keep its profile, identity, ports and installer distinct from Tauri (`src/profile.rs`).

## Local commands

Run from the root with Rust stable and Node.js 20+ (CI uses 22). See [CONTRIBUTING.md](CONTRIBUTING.md) for native dependencies and [CI](.github/workflows/ci.yml) for the full checks.

| Task | Command |
| --- | --- |
| Install tooling and JS dependencies | `rustup component add rustfmt clippy` then `npm ci` |
| Tauri desktop with IPC | `npm run tauri dev` (`npm run dev` starts Vite alone) |
| Slint with temporary data and OS clipboard disabled | `cargo run --locked -p clipnet-slint -- --demo` (omit `-- --demo` for normal use) |
| Local Hub | `cargo run --locked -p clipnet-hub -- --bind 127.0.0.1:48220 --tls --cert-dir ./hub-certs` |
| Typecheck and build UI | `npm run typecheck` then `npm run build` to populate `dist/` before workspace checks |
| Version script tests | `node --test scripts/resolve-build-version.test.mjs` |
| Format and lint | `cargo fmt --all -- --check` then `cargo clippy --workspace --all-targets -- -D warnings` |
| Standalone Hub | `cargo check --locked -p clipnet-hub` |
| All Rust tests | `cargo test --workspace --locked` |
| Core and Hub only | `cargo test --locked -p clipnet-core -p clipnet-hub` |

## Change boundaries

- Preserve Serde wire names in `protocol.rs` and backwards-compatible defaults in `config.rs`. For pairing, crypto or transfer changes, check PIN enforcement, privacy filters, anti-echo handling, path validation and integrity checks as applicable. Integration coverage lives in `crates/clipnet-hub/tests/integration_sync.rs`.
- Keep real clipboard data, invite secrets, profiles and keys out of logs, fixtures and commits. Use temporary `AppPaths::from_roots` and disable the OS clipboard for engine tests.
- Edit sources instead of generated `dist/`, `src-tauri/gen/` or `target/`. Preview packaging versions with `npm run version:resolve`. Clearing `target/` also resets the local revision counter. See [release notes and workflows](docs/ci-cd-and-release.md).

## Installer builds

- When a task asks for an installer or a build that the user can install, prioritize producing the installer for the current operating system and host architecture. Honor an explicitly requested platform, architecture, app variant, or output format.
- Keep the Tauri and Slint builds separate. Use the existing project build scripts and release configuration to select the requested variant and packaging format.
- For Tauri on Windows, use `scripts/build-windows.ps1`. On Ubuntu or Debian, use `scripts/build-ubuntu.sh`. On macOS, use the Tauri build workflow to produce a DMG. For Slint, use `scripts/package-slint.ps1` with the appropriate target and version.
- Verify that the requested installer was generated and report its path and any relevant build or verification limitations. If the current environment cannot build the requested platform, report the blocker and use the appropriate platform's CI workflow when it is available and authorized.
- Producing an installer does not imply installing or launching it. Only install or launch it when the task authorizes that action.
