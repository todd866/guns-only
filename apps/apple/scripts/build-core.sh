#!/bin/bash
# Builds the game for the platform Xcode is building. By hand:
#   PLATFORM_NAME=macosx apps/apple/scripts/build-core.sh
set -euo pipefail
cd "$(dirname "$0")/../../../core"

if [[ "${PLATFORM_NAME:-}" == iphone* && -n "${TARGET_BUILD_DIR:-}" ]]; then
    python3 ../apps/apple/scripts/apron.py "$TARGET_BUILD_DIR/$UNLOCALIZED_RESOURCES_FOLDER_PATH"
fi

# Xcode copies core/assets into the app whole.
/usr/bin/env python3 ../tools/private-mail assets

case "${PLATFORM_NAME:-}" in
iphoneos) target=aarch64-apple-ios ;;
iphonesimulator) target=aarch64-apple-ios-sim ;;
appletvos) target=aarch64-apple-tvos ;;
appletvsimulator) target=aarch64-apple-tvos-sim ;;
macosx) target=aarch64-apple-darwin ;;
*)
    echo "error: PLATFORM_NAME must be iphoneos, iphonesimulator, appletvos, appletvsimulator or macosx" >&2
    exit 1
    ;;
esac

# Private Pacific builds share the normal assets. Only copy the three packed
# files, leaving the terrain generation inputs outside the signed app.
if [[ "${GUNS_PACIFIC:-NO}" == YES && "$PLATFORM_NAME" != iphone* ]]; then
    pack=target/coast/pack
    destination="${TARGET_BUILD_DIR:?}/${UNLOCALIZED_RESOURCES_FOLDER_PATH:?}/Pacific"
    mkdir -p "$destination"
    for name in pacific.gwp pacific.gwr pacific.gwt; do
        [[ -s "$pack/$name" ]] || { echo "error: missing $pack/$name"; exit 1; }
        install -m 644 "$pack/$name" "$destination/$name"
    done
fi

# TV diagnostics need the source revision even when local builds share a
# bundle version. Never include checkout paths, remote URLs or branch names.
if [[ "$PLATFORM_NAME" == appletv* && -n "${TARGET_BUILD_DIR:-}" && -n "${UNLOCALIZED_RESOURCES_FOLDER_PATH:-}" ]]; then
    revision=unknown
    if git rev-parse --verify HEAD >/dev/null 2>&1; then
        revision=$(git rev-parse --short=12 HEAD)
        if ! git diff --quiet HEAD -- . ../apps/apple || [[ -n "$(git ls-files --others --exclude-standard -- . ../apps/apple)" ]]; then
            revision="$revision-dirty"
        fi
    fi
    resources="$TARGET_BUILD_DIR/$UNLOCALIZED_RESOURCES_FOLDER_PATH"
    mkdir -p "$resources"
    printf '%s' "$revision" > "$resources/TVRevision.txt"
fi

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
    IPHONEOS_DEPLOYMENT_TARGET="${IPHONEOS_DEPLOYMENT_TARGET:-18.0}" \
    TVOS_DEPLOYMENT_TARGET="${TVOS_DEPLOYMENT_TARGET:-26.0}" \
    MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-15.0}" \
    cargo build --locked --release --package guns-ffi --lib --target "$target"
