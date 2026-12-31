#!/bin/bash
# Run after a Mac build of the same revision. Use a shutdown Apple TV simulator.
# The second pass starts both processes again from the first Mac's lease log.
set -euo pipefail
ulimit -c 0
cd "$(dirname "$0")/../../.."
sim=${1:?expected a tvOS simulator identifier}
d=${2:?expected an empty evidence directory}
assets=${3:-"$PWD/core/assets"}
mkdir -p "$d"
d=$(cd "$d" && pwd)
test ! -e "$d/profile.txt"
test -e core/target/aarch64-apple-darwin/release/libguns.a
if pgrep -x Simulator >/dev/null; then echo "Simulator interface already open"; exit 1; fi
xcrun simctl list devices available | grep -F "($sim)" | grep 'Apple TV' | grep Shutdown
git rev-parse HEAD >"$d/revision"
# The simulator must also declare the loopback-only Bonjour service.
service=$(awk -F'"' '/service = "_gunsloop/ { print $2 }' apps/apple/Shared/Log.swift)
test -n "$service"
plutil -insert NSBonjourServices.2 -string "$service" -o "$d/Trial.plist" apps/apple/tvOS/Info.plist
id=com.gunsonly.tv.minelink.trial
xcodebuild -project apps/apple/GunsOnly.xcodeproj -scheme 'Guns Only TV' -configuration Release \
    -destination 'generic/platform=tvOS Simulator' -derivedDataPath "$d/products" CODE_SIGNING_ALLOWED=NO \
    SWIFT_ACTIVE_COMPILATION_CONDITIONS=MINE_LINK_LOOPBACK PRODUCT_BUNDLE_IDENTIFIER="$id" \
    INFOPLIST_FILE="$d/Trial.plist" build >"$d/build.log" 2>&1
app="$d/products/Build/Products/Release-appletvsimulator/Guns Only.app"
test "$(plutil -extract CFBundleIdentifier raw "$app/Info.plist")" = "$id"
plutil -extract NSBonjourServices json -o - "$app/Info.plist" | grep -F "$service"

host=
guest=
cleanup() {
    if [[ -n "$host" ]]; then
        kill "$host" 2>/dev/null || true
        wait "$host" || true
    fi
    if [[ -n "$guest" ]]; then
        xcrun simctl terminate "$sim" "$id" 2>/dev/null || true
        wait "$guest" || true
    fi
    xcrun simctl shutdown "$sim"
}
xcrun simctl boot "$sim"
trap cleanup EXIT
xcrun simctl bootstatus "$sim" >"$d/boot.log" 2>&1
xcrun simctl install "$sim" "$app"
for step in start resume; do
    log="$d/tv-$step.log"
    apps/apple/scripts/check-mine-link.sh "$assets" "$d/profile.txt" "$step" >"$d/mac-$step.log" 2>&1 &
    host=$!
    xcrun simctl launch --console "$sim" "$id" --mine-trial >"$log" 2>&1 &
    guest=$!
    for ((i=1; i<=105; i++)); do
        sleep 1
        if grep -q 'Mine Link trial host=0 bank=12 ' "$log"; then
            xcrun simctl io "$sim" screenshot --type=png "$d/$step.png"
            break
        fi
        if ! kill -0 "$host" 2>/dev/null || ! kill -0 "$guest" 2>/dev/null; then break; fi
    done
    grep 'Mine Link trial host=0 bank=12 ' "$log"
    wait "$host"
    host=
    grep 'Mac bank 12 ' "$d/mac-$step.log"
    xcrun simctl terminate "$sim" "$id"
    wait "$guest" || true
    guest=
done
grep 'restored lease bytes' "$d/mac-resume.log"
