#!/bin/bash
# Installs the app in a simulated Apple TV, lets the demo fly, and keeps the evidence.
#
#   fly-in-simulator.sh APP_PATH OUT_DIR [RUNTIME] [DEVICE]
#   fly-in-simulator.sh "build/Guns Only.app" shots tvOS-26-5 "Apple TV 4K (3rd generation)"
#
# Leaves screenshots, a video, the app's log, the system log and any crash report in OUT_DIR.
# Fails if the app stops early, never draws, draws blank pictures or draws the same one twice.
set -euo pipefail

app=$1
out=$2
runtime=${3:-tvOS-26-5}
device=${4:-Apple TV 4K (3rd generation)}
bundle=com.gunsonly.tv
here=$(cd "$(dirname "$0")" && pwd)

mkdir -p "$out"
started=$(mktemp)
log="$out/app.log"

udid=$(xcrun simctl list devices available --json | jq -r --arg runtime "$runtime" --arg device "$device" '
    .devices | to_entries[] | select(.key | endswith($runtime)) | .value[]
    | select(.name == $device) | .udid' | head -n 1)
if [ -z "$udid" ]; then
    echo "::error::no simulator called $device on $runtime"
    xcrun simctl list devices available
    exit 1
fi
echo "simulator $udid: $device, $runtime"
[ -z "${GITHUB_OUTPUT:-}" ] || echo "udid=$udid" >>"$GITHUB_OUTPUT"

xcrun simctl boot "$udid" 2>/dev/null || true # already booted is fine
xcrun simctl bootstatus "$udid" -b
xcrun simctl install "$udid" "$app"

# This command lives exactly as long as the app does, so its end means a crash or an exit.
xcrun simctl launch --console-pty --terminate-running-process "$udid" "$bundle" --demo >"$log" 2>&1 &
flight=$!

evidence() {
    xcrun simctl spawn "$udid" log show --last 10m --style compact \
        --predicate 'process == "Guns Only"' >"$out/system.log" 2>&1 || true
    find "$HOME/Library/Logs/DiagnosticReports" -name 'Guns Only*' -newer "$started" \
        -exec cp {} "$out/" \; 2>/dev/null || true
}

fail() {
    echo "::error::$1"
    echo "---- last of the app's log"
    tail -n 60 "$log" || true
    kill "$flight" 2>/dev/null || true
    evidence
    exit 1
}

# Waits for a line in the app's log, or gives up after the given seconds.
await() {
    local words=$1 limit=$2 waited=0
    until grep -q -- "$words" "$log"; do
        kill -0 "$flight" 2>/dev/null || fail "the app stopped before it logged \"$words\""
        [ "$waited" -lt "$limit" ] || fail "no \"$words\" within $limit seconds"
        sleep 1
        waited=$((waited + 1))
    done
}

shoot() { xcrun simctl io "$udid" screenshot --type=png "$out/$1.png"; }

await "first picture shown" 120
sleep 1
shoot 1-title

await "demo: cockpit" 90
xcrun simctl io "$udid" recordVideo --codec=h264 --force "$out/flight.mp4" 2>"$out/recording.log" &
recording=$!
sleep 1
shoot 2-cockpit
await "demo: turning" 90
sleep 2
shoot 3-turning
await "demo: chase" 90
sleep 1
shoot 4-chase
await "demo: paused" 90
sleep 1
shoot 5-paused
await "demo: remote" 90
sleep 3
shoot 6-remote
kill -INT "$recording" 2>/dev/null || true
wait "$recording" || echo "::warning::the simulator could not record a video"

await "demo: done" 120
kill -0 "$flight" 2>/dev/null || fail "the app stopped at the end of the demo"
if grep -E "\[guns\] error:|panicked at|Fatal error" "$log"; then fail "the app logged an error"; fi

xcrun simctl terminate "$udid" "$bundle" || true
wait "$flight" 2>/dev/null || true
evidence
if ls "$out"/*.ips >/dev/null 2>&1; then
    echo "::error::the app left a crash report"
    exit 1
fi
python3 "$here/check-shots.py" "$out"/[1-6]-*.png
grep -E "graphics|display|pictures a second" "$log" | head -n 40
