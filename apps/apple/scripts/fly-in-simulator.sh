#!/bin/bash
# Installs the app in a simulated Apple TV or iPhone, lets the demo fly, and keeps the evidence.
#
#   fly-in-simulator.sh APP_PATH OUT_DIR [RUNTIME] [DEVICE]
#   fly-in-simulator.sh "build/Guns Only.app" shots tvOS-26-5 "Apple TV 4K (3rd generation)"
#   fly-in-simulator.sh "build/Guns Only.app" shots iOS-18-5 "iPhone 16 Pro"
#
# Leaves screenshots, a video, the app's log, the system log and any crash report in OUT_DIR.
# Fails if the app stops early, never draws, draws blank pictures or draws the same one twice.
set -euo pipefail

app=$1
out=$2
bundle=$(/usr/libexec/PlistBuddy -c "Print :CFBundleIdentifier" "$app/Info.plist" 2>/dev/null \
    || python3 -c 'import plistlib, sys; print(plistlib.load(open(sys.argv[1], "rb"))["CFBundleIdentifier"])' "$app/Info.plist" 2>/dev/null \
    || echo com.gunsonly.tv)
if [ "$bundle" = "com.gunsonly.ios" ]; then
    runtime=${3:-iOS}
    device=${4:-iPhone 16 Pro}
else
    runtime=${3:-tvOS-26-5}
    device=${4:-Apple TV 4K (3rd generation)}
fi
here=$(cd "$(dirname "$0")" && pwd)

mkdir -p "$out"
started=$(mktemp)
log="$out/app.log"

udid=$(xcrun simctl list devices available --json | jq -r --arg runtime "$runtime" --arg device "$device" '
    .devices | to_entries | sort_by(.key) | reverse[]
    | select(.key | endswith($runtime) or contains("SimRuntime." + $runtime + "-"))
    | .value[] | select(.name == $device) | .udid' | head -n 1)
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

# A picture that must not be the one before it. A busy machine says that it has moved on seconds before anybody sees it.
shoot_after() {
    local before=$1 now=$2
    for _ in 1 2 3 4 5 6; do
        shoot "$now"
        cmp -s "$out/$before.png" "$out/$now.png" || return 0
        sleep 1
    done
}

await "first picture shown" 120
sleep 1
shoot 1-cockpit
xcrun simctl io "$udid" recordVideo --codec=h264 --force "$out/flight.mp4" 2>"$out/recording.log" &
recording=$!
await "demo: turning" 90
sleep 2
shoot_after 1-cockpit 2-turning
await "demo: chase" 90
sleep 1
shoot_after 2-turning 3-chase
await "demo: paused" 90
sleep 1
shoot_after 3-chase 4-paused
await "demo: remote" 90
sleep 3
shoot_after 4-paused 5-remote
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
python3 "$here/check-shots.py" "$out"/[1-5]-*.png
grep -E "graphics|display|pictures a second" "$log" | head -n 40
