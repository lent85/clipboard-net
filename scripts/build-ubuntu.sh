#!/usr/bin/env bash
set -euo pipefail
shopt -s nullglob

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"

ARCH="auto"
BUNDLES="deb,appimage"
INCLUDE_HUB=false
INSTALL_DEPS=false
INSTALL_APT_DEPS=false
SKIP_TESTS=false
SKIP_CHECKSUMS=false
VERSION_OVERRIDE=""
OUTPUT_DIR=""
DRY_RUN=false

APT_PACKAGES=(
  build-essential
  pkg-config
  libssl-dev
  file
  curl
  wget
  libgtk-3-dev
  libwebkit2gtk-4.1-dev
  libayatana-appindicator3-dev
  librsvg2-dev
  libxdo-dev
  patchelf
  libx11-dev
  libxcb1-dev
  libxcb-render0-dev
  libxcb-shape0-dev
  libxcb-xfixes0-dev
)

usage() {
  cat <<'EOF'
Usage: ./scripts/build-ubuntu.sh [options]

Options:
  --arch <auto|x64|arm64>   Target architecture (default: auto)
  --bundles <list>          Comma-separated bundles: deb, appimage
                            (default: deb,appimage)
  --include-hub             Also build standalone clipnet-hub binary
  --install-deps            Force npm ci / npm install before building
  --install-apt-deps        Install missing Ubuntu/Debian build dependencies via apt-get
  --skip-tests              Skip tests for the Tauri release and shared Rust crates
  --skip-checksums          Skip generating SHA256SUMS.txt
  --version <X.Y.Z>         Override version via CLIPNET_VERSION_OVERRIDE
  --output-dir <path>       Directory to stage built packages
                            (default: target/packages/linux-<arch>)
  --dry-run                 Print resolved plan without running build commands
  -h, --help                Show this help message

Examples:
  ./scripts/build-ubuntu.sh
  ./scripts/build-ubuntu.sh --bundles deb --install-apt-deps
  ./scripts/build-ubuntu.sh --bundles deb,appimage --include-hub
  ./scripts/build-ubuntu.sh --version 0.2.0 --dry-run
EOF
}

require_value() {
  local flag="$1"
  if [[ $# -lt 2 || -z "${2:-}" ]]; then
    echo "Error: $flag requires a value." >&2
    exit 1
  fi
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --arch)
      require_value "$@"
      ARCH="$2"
      shift 2
      ;;
    --bundles)
      require_value "$@"
      BUNDLES="$2"
      shift 2
      ;;
    --include-hub)
      INCLUDE_HUB=true
      shift
      ;;
    --install-deps)
      INSTALL_DEPS=true
      shift
      ;;
    --install-apt-deps)
      INSTALL_APT_DEPS=true
      shift
      ;;
    --skip-tests)
      SKIP_TESTS=true
      shift
      ;;
    --skip-checksums)
      SKIP_CHECKSUMS=true
      shift
      ;;
    --version)
      require_value "$@"
      VERSION_OVERRIDE="$2"
      shift 2
      ;;
    --output-dir)
      require_value "$@"
      OUTPUT_DIR="$2"
      shift 2
      ;;
    --dry-run)
      DRY_RUN=true
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "Error: Unknown option '$1'. Use --help for usage." >&2
      exit 1
      ;;
  esac
done

detect_host_arch() {
  case "$(uname -m)" in
    x86_64|amd64) echo "x64" ;;
    aarch64|arm64) echo "arm64" ;;
    *)
      echo "Error: Unsupported Linux architecture '$(uname -m)'. Pass --arch x64 or --arch arm64." >&2
      exit 1
      ;;
  esac
}

require_cmd() {
  local cmd="$1"
  local hint="$2"
  if ! command -v "$cmd" >/dev/null 2>&1; then
    echo "Error: Missing required command '$cmd'. $hint" >&2
    exit 1
  fi
}

HOST_ARCH="$(detect_host_arch)"
if [[ "$ARCH" == "auto" ]]; then
  RESOLVED_ARCH="$HOST_ARCH"
else
  RESOLVED_ARCH="$ARCH"
fi

case "$RESOLVED_ARCH" in
  x64)
    TARGET_TRIPLE="x86_64-unknown-linux-gnu"
    HUB_ASSET="clipnet-hub-linux-x86_64"
    ;;
  arm64)
    TARGET_TRIPLE="aarch64-unknown-linux-gnu"
    HUB_ASSET="clipnet-hub-linux-arm64"
    ;;
  *)
    echo "Error: Invalid --arch '$ARCH'. Allowed values: auto, x64, arm64." >&2
    exit 1
    ;;
esac

IFS=',' read -ra RAW_BUNDLES <<< "$BUNDLES"
BUNDLE_LIST=()
declare -A SEEN_BUNDLES=()
for raw in "${RAW_BUNDLES[@]}"; do
  b="$(echo "$raw" | tr '[:upper:]' '[:lower:]' | xargs)"
  [[ -z "$b" ]] && continue
  case "$b" in
    deb|appimage)
      if [[ -z "${SEEN_BUNDLES[$b]:-}" ]]; then
        BUNDLE_LIST+=("$b")
        SEEN_BUNDLES["$b"]=1
      fi
      ;;
    *)
      echo "Error: Unsupported Linux bundle '$b'. Allowed values: deb, appimage." >&2
      exit 1
      ;;
  esac
done

if [[ "${#BUNDLE_LIST[@]}" -eq 0 ]]; then
  echo "Error: No bundle formats specified. Use --bundles deb,appimage." >&2
  exit 1
fi

BUNDLE_CSV="$(IFS=','; echo "${BUNDLE_LIST[*]}")"

if [[ -z "$OUTPUT_DIR" ]]; then
  RESOLVED_OUTPUT_DIR="${REPO_ROOT}/target/packages/linux-${RESOLVED_ARCH}"
elif [[ "$OUTPUT_DIR" == /* ]]; then
  RESOLVED_OUTPUT_DIR="$OUTPUT_DIR"
else
  RESOLVED_OUTPUT_DIR="${REPO_ROOT}/${OUTPUT_DIR}"
fi

cd "$REPO_ROOT"

if [[ -n "$VERSION_OVERRIDE" ]]; then
  export CLIPNET_VERSION_OVERRIDE="$VERSION_OVERRIDE"
fi

require_cmd node "Install Node.js >= 20."
require_cmd npm "Install Node.js >= 20 (includes npm)."
require_cmd rustc "Install Rust via https://rustup.rs/."
require_cmd cargo "Install Rust via https://rustup.rs/."
require_cmd rustup "Install Rust via https://rustup.rs/."

VERSION_INFO="$(node scripts/resolve-build-version.mjs --json)"
RESOLVED_VERSION="$(node -e 'const d = JSON.parse(process.argv[1]); console.log(d.version);' "$VERSION_INFO")"
VERSION_SOURCE="$(node -e 'const d = JSON.parse(process.argv[1]); console.log(d.source);' "$VERSION_INFO")"
GIT_SHA="$(node -e 'const d = JSON.parse(process.argv[1]); console.log(d.gitSha);' "$VERSION_INFO")"

SHOULD_INSTALL_DEPS=false
if [[ "$INSTALL_DEPS" == true || ! -d "${REPO_ROOT}/node_modules" ]]; then
  SHOULD_INSTALL_DEPS=true
fi

HAS_TARGET=false
if rustup target list --installed | grep -Fxq "$TARGET_TRIPLE"; then
  HAS_TARGET=true
fi

CAN_RUN_TESTS=false
if [[ "$SKIP_TESTS" == false && "$HOST_ARCH" == "$RESOLVED_ARCH" ]]; then
  CAN_RUN_TESTS=true
fi

MISSING_APT=()
if command -v dpkg-query >/dev/null 2>&1; then
  for pkg in "${APT_PACKAGES[@]}"; do
    status="$(dpkg-query -W -f='${Status}' "$pkg" 2>/dev/null || true)"
    if [[ "$status" != "install ok installed" ]]; then
      MISSING_APT+=("$pkg")
    fi
  done
fi

echo "ClipboardNet Ubuntu/Debian Build Plan"
echo "  Version      : ${RESOLVED_VERSION} (source=${VERSION_SOURCE}, commit=${GIT_SHA})"
if [[ "$VERSION_SOURCE" == "local-revision" ]]; then
  echo "  Note         : Local revision is reserved when the Tauri build starts."
fi
echo "  Host Arch    : ${HOST_ARCH}"
echo "  Target Arch  : ${RESOLVED_ARCH} (${TARGET_TRIPLE})"
echo "  Bundles      : ${BUNDLE_CSV}"
echo "  Include Hub  : ${INCLUDE_HUB}"
echo "  Install Deps : ${SHOULD_INSTALL_DEPS}"
echo "  Run Tests    : ${CAN_RUN_TESTS}"
echo "  Output Dir   : ${RESOLVED_OUTPUT_DIR}"
if [[ "${#MISSING_APT[@]}" -gt 0 ]]; then
  echo "  Missing APT  : ${MISSING_APT[*]}"
fi

if [[ "$HOST_ARCH" != "$RESOLVED_ARCH" ]]; then
  echo ""
  echo "[clipnet] Warning: Cross-compiling Tauri Linux bundles (${HOST_ARCH} -> ${RESOLVED_ARCH}) requires matching multiarch C/WebKitGTK dev libraries."
fi

if [[ "$DRY_RUN" == true ]]; then
  echo ""
  echo "[dry-run] Planned commands:"
  if [[ "${#MISSING_APT[@]}" -gt 0 && "$INSTALL_APT_DEPS" == true ]]; then
    echo "  sudo apt-get update && sudo apt-get install -y ${MISSING_APT[*]}"
  fi
  if [[ "$HAS_TARGET" == false ]]; then
    echo "  rustup target add ${TARGET_TRIPLE}"
  fi
  if [[ "$SHOULD_INSTALL_DEPS" == true ]]; then
    if [[ -f "${REPO_ROOT}/package-lock.json" ]]; then
      echo "  npm ci"
    else
      echo "  npm install"
    fi
  fi
  if [[ "$CAN_RUN_TESTS" == true ]]; then
    echo "  cargo test -p clipboard-net -p clipnet-core -p clipnet-hub --locked --target ${TARGET_TRIPLE}"
  elif [[ "$SKIP_TESTS" == false ]]; then
    echo "  (skip tests: cross-compiling ${RESOLVED_ARCH} on ${HOST_ARCH} host)"
  fi
  if [[ "$INCLUDE_HUB" == true ]]; then
    echo "  cargo build --release --locked --target ${TARGET_TRIPLE} -p clipnet-hub"
  fi
  echo "  NO_STRIP=true APPIMAGE_EXTRACT_AND_RUN=1 node scripts/tauri-build.mjs --target ${TARGET_TRIPLE} --bundles ${BUNDLE_CSV}"
  exit 0
fi

if [[ "${#MISSING_APT[@]}" -gt 0 ]]; then
  if [[ "$INSTALL_APT_DEPS" == true ]]; then
    echo ""
    echo "==> Installing missing Ubuntu/Debian build dependencies"
    sudo apt-get update
    sudo apt-get install -y "${MISSING_APT[@]}"
  else
    echo "" >&2
    echo "Error: Missing required system packages: ${MISSING_APT[*]}" >&2
    echo "Re-run with --install-apt-deps or install them manually:" >&2
    echo "  sudo apt-get update && sudo apt-get install -y ${MISSING_APT[*]}" >&2
    exit 1
  fi
fi

if [[ "$HAS_TARGET" == false ]]; then
  echo ""
  echo "==> Installing Rust target ${TARGET_TRIPLE}"
  rustup target add "$TARGET_TRIPLE"
fi

if [[ "$SHOULD_INSTALL_DEPS" == true ]]; then
  echo ""
  if [[ -f "${REPO_ROOT}/package-lock.json" ]]; then
    echo "==> Installing frontend dependencies (npm ci)"
    npm ci
  else
    echo "==> Installing frontend dependencies (npm install)"
    npm install
  fi
fi

if [[ "$CAN_RUN_TESTS" == true ]]; then
  echo ""
  echo "==> Testing Tauri, core, and Hub (${TARGET_TRIPLE})"
  cargo test -p clipboard-net -p clipnet-core -p clipnet-hub --locked --target "$TARGET_TRIPLE"
elif [[ "$SKIP_TESTS" == false ]]; then
  echo ""
  echo "[clipnet] Skipping tests: cannot execute ${RESOLVED_ARCH} test binaries on ${HOST_ARCH} host."
fi

if [[ "$INCLUDE_HUB" == true ]]; then
  echo ""
  echo "==> Building standalone clipnet-hub (${TARGET_TRIPLE})"
  cargo build --release --locked --target "$TARGET_TRIPLE" -p clipnet-hub
fi

echo ""
echo "==> Building Tauri bundles (${BUNDLE_CSV}) for ${TARGET_TRIPLE}"
# Ubuntu 24.04+ ships ELF .relr.dyn sections unsupported by linuxdeploy's bundled strip.
export NO_STRIP=true
export APPIMAGE_EXTRACT_AND_RUN=1
node scripts/tauri-build.mjs --target "$TARGET_TRIPLE" --bundles "$BUNDLE_CSV"

echo ""
echo "==> Staging artifacts to ${RESOLVED_OUTPUT_DIR}"
mkdir -p "$RESOLVED_OUTPUT_DIR"
BUNDLE_ROOT="${REPO_ROOT}/target/${TARGET_TRIPLE}/release/bundle"
STAGED_FILES=()

for b in "${BUNDLE_LIST[@]}"; do
  case "$b" in
    deb)
      search_dir="${BUNDLE_ROOT}/deb"
      files=("${search_dir}"/*.deb)
      ;;
    appimage)
      search_dir="${BUNDLE_ROOT}/appimage"
      files=("${search_dir}"/*.AppImage)
      ;;
  esac

  if [[ "${#files[@]}" -eq 0 ]]; then
    echo "Error: No '${b}' bundle files found in '${search_dir}'." >&2
    exit 1
  fi

  for f in "${files[@]}"; do
    dest="${RESOLVED_OUTPUT_DIR}/$(basename "$f")"
    cp -f "$f" "$dest"
    if [[ "$b" == "appimage" ]]; then
      chmod +x "$dest"
    fi
    STAGED_FILES+=("$dest")
  done
done

if [[ "$INCLUDE_HUB" == true ]]; then
  hub_src="${REPO_ROOT}/target/${TARGET_TRIPLE}/release/clipnet-hub"
  if [[ ! -f "$hub_src" ]]; then
    echo "Error: Missing hub binary at '${hub_src}'." >&2
    exit 1
  fi
  hub_dest="${RESOLVED_OUTPUT_DIR}/${HUB_ASSET}"
  cp -f "$hub_src" "$hub_dest"
  chmod +x "$hub_dest"
  STAGED_FILES+=("$hub_dest")
fi

if [[ "$SKIP_CHECKSUMS" == false ]]; then
  require_cmd sha256sum "Install coreutils to generate SHA256SUMS.txt."
  sum_path="${RESOLVED_OUTPUT_DIR}/SHA256SUMS.txt"
  : > "$sum_path"
  for f in "${STAGED_FILES[@]}"; do
    (cd "$RESOLVED_OUTPUT_DIR" && sha256sum "$(basename "$f")") >> "$sum_path"
  done
fi

echo ""
echo "Build completed successfully!"
for f in "${STAGED_FILES[@]}"; do
  size="$(du -h "$f" | cut -f1)"
  echo "  - $(basename "$f") (${size})"
done
if [[ "$SKIP_CHECKSUMS" == false ]]; then
  echo "  - SHA256SUMS.txt"
fi
echo "Location: ${RESOLVED_OUTPUT_DIR}"
