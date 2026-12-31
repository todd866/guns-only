#!/bin/bash
# Run after the native release build. Optionally pass the app's packaged assets.
set -euo pipefail
cd "$(dirname "$0")/../../../core"
lib=target/aarch64-apple-darwin/release
out=target/mac-quality
mkdir -p "$out"
xcrun swiftc -swift-version 6 -I crates/guns-ffi/include ../apps/apple/scripts/MacQuality.swift \
    -L "$lib" -lguns -liconv -lobjc -framework MetalFX -framework Metal \
    -framework QuartzCore -framework CoreGraphics -framework CoreFoundation -framework Foundation \
    -o "$out/check"
assets=${1:-"$PWD/assets"}
check() {
    local tier=$1 expected=$2
    shift 2
    "$out/check" "$assets" "$@" 2>&1 | tee "$out/$tier.log"
    grep -Fq "Mac rendering: $tier scene $expected" "$out/$tier.log"
    if grep -Eq 'panicked|\[ERROR\]|enlarging with MetalFX' "$out/$tier.log"; then exit 1; fi
}
check standard '(1050, 590)'
check Ultra '(2560, 1440)' --ultra --metalfx
