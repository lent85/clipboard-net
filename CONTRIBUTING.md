# Contributing to ClipboardNet

Thank you for your interest in contributing to **ClipboardNet**!

## Prerequisites

- **Rust:** Stable toolchain (`>= 1.100` for workspace checks) with `rustfmt` and `clippy` components installed
- **Node.js:** `>= 20` (CI runs Node `22`) with `npm`
- **Ubuntu / Debian system libraries:**
  ```bash
  sudo apt update && sudo apt install -y \
    build-essential pkg-config libssl-dev \
    libgtk-3-dev libwebkit2gtk-4.1-dev libayatana-appindicator3-dev \
    librsvg2-dev libxdo-dev patchelf libx11-dev libxkbcommon-x11-dev \
    libxcb1-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev
  ```
- **Windows 10 / 11 (x86_64 & ARM64):** Visual Studio Build Tools (Desktop development with C++ workload) and WebView2 Runtime
- **macOS 11+ (Apple Silicon & Intel):** Xcode Command Line Tools (`xcode-select --install`)

## Local Development

Install JavaScript dependencies and launch the Tauri desktop app in dev mode:

```bash
npm ci
npm run tauri dev
```

Run Slint with a temporary profile and sample history. Omit `-- --demo` to use the separate Slint profile and system clipboard.

```bash
cargo run --locked -p clipnet-slint -- --demo
```

Run the standalone Hub / Relay server locally:

```bash
cargo run -p clipnet-hub -- --bind 127.0.0.1:48220 --tls --cert-dir ./hub-certs
```

## Pre-PR Verification Checklist

After `npm ci`, run the checks below from the repository root. Build the UI first to populate `dist/` for Tauri. CI runs TypeScript as part of the build and uses a stub `dist/index.html` in its separate Rust job.

```bash
node --test scripts/resolve-build-version.test.mjs
npm run typecheck
npm run build
cargo fmt --all -- --check
cargo check --locked -p clipnet-hub
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
```

If you modify `Dockerfile` or `docker-compose.yml`, also verify:

```bash
docker compose config > /dev/null
docker build -t clipnet-hub:local .
```

## Pull Request Guidelines

1. Branch from `main` using a descriptive branch name (e.g., `feat/ssh-jump-host`, `fix/xfixes-incr`).
2. Keep changes focused and include unit or integration tests (`crates/clipnet-hub/tests/`) for new behavior or bug fixes.
3. Update `CHANGELOG.md` under `## [Unreleased]` for user-visible changes.

## Release Process

CI branch builds use `MAJOR.MINOR.<base_patch + commit_count>`. Local `npm run tauri:build` and unversioned Slint packages in a Git checkout also advance a checkout-specific counter in `target/build-version/revisions.json`. Preview the next version with `npm run version:resolve`. See [versioning and release workflows](docs/ci-cd-and-release.md) for overrides and tag builds.

Releases are automated via `.github/workflows/release.yml` when pushing a version tag `vX.Y.Z` (choose a `MINOR` bump such as `v0.2.0`, or a `PATCH` greater than the last branch build patch, so formal releases always sort newer than branch builds):

1. Update the version identically across:
   - `Cargo.toml` (`[workspace.package].version`)
   - `package.json` (`"version"`)
   - `src-tauri/tauri.conf.json` (`"version"`)
   - `Cargo.lock` / `package-lock.json` if needed (run `cargo check --workspace` / `npm install --package-lock-only`)
2. Move `[Unreleased]` entries in `CHANGELOG.md` under `[X.Y.Z] - YYYY-MM-DD`.
3. Commit the release preparation, create an annotated tag, and push:
   ```bash
   git tag -a vX.Y.Z -m "Release vX.Y.Z"
   git push origin main --tags
   ```
4. GitHub Actions will verify version alignment, build all 6 release targets (Windows x86_64 `.msi`/`.exe`, Windows ARM64 `.exe`, Ubuntu/Debian x86_64 & ARM64 `.deb`/`.AppImage`, macOS ARM64 & x86_64 `.dmg`, plus standalone `clipnet-hub` binaries), generate `SHA256SUMS.txt`, push the multi-arch `clipnet-hub` image (`linux/amd64`, `linux/arm64`) to GHCR, and publish the GitHub Release. The separate [Slint workflow](.github/workflows/slint-preview.yml) uploads installers to Actions artifacts.

