#!/bin/bash
# Builds the game for the platform Xcode is building. By hand:
#   PLATFORM_NAME=macosx apps/apple/scripts/build-core.sh
set -euo pipefail
cd "$(dirname "$0")/../../../core"

# Xcode copies core/assets into the app whole.
/usr/bin/env python3 ../tools/private-mail assets

case "${PLATFORM_NAME:-}" in
appletvos) target=aarch64-apple-tvos ;;
appletvsimulator) target=aarch64-apple-tvos-sim ;;
macosx) target=aarch64-apple-darwin ;;
*)
    echo "error: PLATFORM_NAME must be appletvos, appletvsimulator or macosx" >&2
    exit 1
    ;;
esac

# Xcode doesn't pass on the shell's PATH. Rust is in one of these, depending on whether rustup or
# Homebrew installed it.
tools="$HOME/.cargo/bin:/opt/homebrew/opt/rustup/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin"
if ! PATH="$tools" command -v cargo >/dev/null; then
    echo "error: cargo not found. Install Rust from https://rustup.rs" >&2
    exit 1
fi

# Xcode's environment aims every compiler at the app's system, which breaks the build scripts that have
# to run on the Mac itself, so cargo gets a clean one.
exec env -i HOME="$HOME" PATH="$tools" \
    ${DEVELOPER_DIR:+DEVELOPER_DIR="$DEVELOPER_DIR"} \
    TVOS_DEPLOYMENT_TARGET="${TVOS_DEPLOYMENT_TARGET:-26.0}" \
    MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-15.0}" \
    cargo build --locked --release --package guns-ffi --lib --target "$target"
