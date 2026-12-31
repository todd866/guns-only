#!/bin/bash
# Run the existing controller journeys without launching the XCTest host.
# Supply a dedicated, shutdown tvOS simulator, a simulator app and a fresh directory.
set -euo pipefail
sim=${1:?tvOS simulator UUID}
app=${2:?simulator app}
out=${3:?new log directory}
bundle=com.gunsonly.tv
case "${4:-all}" in all|reconnect|tank) ;; *) echo "Expected all, reconnect or tank" >&2; exit 2 ;; esac
xcrun simctl list devices available -j | python3 -c '
import json, sys
devices = json.load(sys.stdin)["devices"]
if not any(d["udid"] == sys.argv[1] and d["state"] == "Shutdown"
           for runtime, rows in devices.items() if ".tvOS-" in runtime for d in rows):
    sys.exit("Expected a shutdown tvOS simulator")
' "$sim"
test "$(plutil -extract CFBundleIdentifier raw "$app/Info.plist")" = "$bundle"
test "$(plutil -extract CFBundleSupportedPlatforms.0 raw "$app/Info.plist")" = AppleTVSimulator
mkdir "$out"
cp "$app/TVRevision.txt" "$out/revision"
guest=
stop_game() {
    if [[ -n "$guest" ]]; then
        xcrun simctl terminate "$sim" "$bundle" >/dev/null 2>&1 || true
        wait "$guest" || true
        guest=
    fi
}
cleanup() {
    stop_game
    xcrun simctl shutdown "$sim"
}
xcrun simctl boot "$sim"
trap cleanup EXIT
xcrun simctl bootstatus "$sim" >"$out/boot.log" 2>&1
xcrun simctl install "$sim" "$app"
data=$(xcrun simctl get_app_container "$sim" "$bundle" data)
test -d "$data/tmp"
journey() {
    local name=$1 log="$out/$1.log" last= step= started=$SECONDS changed=$SECONDS
    shift
    local token shots= shot
    token=$(uuidgen)
    case "$name" in
        tank) shots="tankHold tankList tankAsk tankFire tankDrive tankBack" ;;
        quick-*) shots="quickReturn quickDrive" ;;
        mars|venus|alaska|moon) shots="moonDescent moonGuide moonLoad" ;;
        tour) shots="tourerDrive" ;;
    esac
    SIMCTL_CHILD_COUCH_CAPTURE="$token" SIMCTL_CHILD_COUCH_STEPS="$shots" \
    xcrun simctl launch --console "$sim" "$bundle" --silent --check-base --check-couch --log-couch "$@" >"$log" 2>&1 &
    guest=$!
    while (( SECONDS-started < 300 && SECONDS-changed < 90 )); do
        sleep 0.25
        kill -0 "$guest" 2>/dev/null || break
        step=$(sed -n 's/^Couch step //p' "$log" | tail -1)
        if [[ "$step" == failed* ]]; then break; fi
        if [[ "$step" == done ]]; then
            for shot in $shots; do
                test -s "$out/$name-$shot.png" || { echo "Missing $name-$shot" >&2; return 1; }
            done
            echo "$name passed"
            stop_game
            return 0
        fi
        if [[ "$step" != "$last" ]]; then
            changed=$SECONDS
            last=$step
            for shot in $shots; do
                if [[ "$step" == "$shot" ]]; then
                    xcrun simctl io "$sim" screenshot --type=png "$out/$name-$step.png"
                    touch "$data/tmp/couch-$token-$step"
                fi
            done
        fi
    done
    echo "Journey $name stopped at $step" >&2
    tail -20 "$log" >&2
    # A stalled PineBoard can block both launch and terminate. A failed
    # journey owns this dedicated boot, so let shutdown release the client.
    trap - EXIT
    xcrun simctl shutdown "$sim"
    wait "$guest" || true
    return 1
}
if [[ ${4:-all} != reconnect ]]; then journey tank --check-tank; fi
if [[ ${4:-all} == tank ]]; then exit 0; fi
for trip in quick-left quick-right; do journey "$trip" "--check-$trip"; done
if [[ ${4:-all} == reconnect ]]; then exit 0; fi
for world in mars venus alaska moon; do journey "$world" --check-moon "--$world"; done
for trip in handoff swap jet first-jet walk wing tour parked-pass karts; do journey "$trip" "--check-$trip"; done
