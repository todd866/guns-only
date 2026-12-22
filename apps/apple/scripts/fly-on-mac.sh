#!/bin/bash
# Lets the Mac app fly its demo in a window, and keeps the evidence.
#
#   fly-on-mac.sh APP_PATH OUT_DIR
#
# Leaves the app's log, screenshots where the system allows them, and any crash report in OUT_DIR.
# Fails if the app stops early, never draws or logs an error.
set -euo pipefail

app=$1
out=$2
mkdir -p "$out"
started=$(mktemp)
log="$out/app.log"

"$app/Contents/MacOS/Guns Only" --demo >"$log" 2>&1 &
flight=$!

fail() {
    echo "::error::$1"
    tail -n 60 "$log" || true
    kill "$flight" 2>/dev/null || true
    sleep 5 # a crash report takes a moment to be written
    find "$HOME/Library/Logs/DiagnosticReports" -name 'Guns Only*' -newer "$started" -exec cp {} "$out/" \; || true
    exit 1
}

await() {
    local words=$1 limit=$2 waited=0
    until grep -q -- "$words" "$log"; do
        kill -0 "$flight" 2>/dev/null || fail "the app stopped before it logged \"$words\""
        [ "$waited" -lt "$limit" ] || fail "no \"$words\" within $limit seconds"
        sleep 1
        waited=$((waited + 1))
    done
}

# Taking a picture of the screen needs permission that a hosted runner may not have.
shoot() { screencapture -x "$out/$1.png" || echo "::warning::no picture of the screen: $1"; }

await "first picture shown" 60
sleep 1
shoot 1-cockpit
await "demo: turning" 60
sleep 2
shoot 2-turning
await "demo: chase" 60
sleep 1
shoot 3-chase
await "demo: paused" 60
sleep 1
shoot 4-paused
await "demo: done" 90
kill -0 "$flight" 2>/dev/null || fail "the app stopped at the end of the demo"
if grep -E "\[guns\] error:|panicked at|Fatal error" "$log"; then fail "the app logged an error"; fi
kill "$flight"
wait "$flight" 2>/dev/null || true
grep -E "graphics|display|pictures a second" "$log" | head -n 40
