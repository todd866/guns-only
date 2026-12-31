#!/bin/bash
# Run after the matching native macOS build. Uses the same Rust library and
# Swift network transport. The test-only service stays separate from LAN play.
set -euo pipefail
cd "$(dirname "$0")/../../.."
lib=core/target/aarch64-apple-darwin/release
test -f "$lib/libguns.a"
xcrun swiftc -swift-version 6 -parse-as-library -D MINE_LINK_LOOPBACK \
    -I core/crates/guns-ffi/include apps/apple/Shared/Log.swift apps/apple/scripts/MetalTrial.swift \
    -L "$lib" -lguns -liconv -lobjc -framework MetalFX -framework Metal \
    -framework QuartzCore -framework CoreGraphics -framework CoreFoundation -framework Foundation \
    -o core/target/mine-loop
if [[ $# -eq 0 ]]; then set -- "$PWD/core/assets"; fi
exec core/target/mine-loop "$@"
