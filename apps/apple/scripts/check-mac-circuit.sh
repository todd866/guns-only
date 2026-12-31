#!/bin/bash
# Run after a native Mac release build. Pass the app's assets directory.
set -euo pipefail
cd "$(dirname "$0")/../../.."
lib=core/target/aarch64-apple-darwin/release
test -f "$lib/libguns.a"
xcrun swiftc -swift-version 6 -parse-as-library -I core/crates/guns-ffi/include \
    apps/apple/scripts/CircuitTrial.swift -L "$lib" -lguns -liconv -lobjc \
    -framework MetalFX -framework Metal -framework QuartzCore -framework CoreGraphics \
    -framework CoreFoundation -framework Foundation -o core/target/circuit-trial
exec core/target/circuit-trial "${1:-$PWD/core/assets}"
