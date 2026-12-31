#!/bin/bash
# Increment the installed developer build in place. No uninstalls, uploads or launches.
set -euo pipefail
cd "$(dirname "$0")/../../.."
: "${GUNS_DEVICE:?paired iPhone name or identifier}"
: "${GUNS_BUNDLE:?installed bundle identifier}"
: "${DEVELOPMENT_TEAM:?signing team}"
out="$PWD/core/target/phone-derived"
mkdir -p "$out"
lock="${TMPDIR:-/tmp}/guns-only-phone-$UID.lock"
mkdir "$lock" || { echo 'A phone update is already in progress.' >&2; exit 1; }
trap 'rmdir "$lock"' EXIT
installed() {
    xcrun devicectl device info apps --device "$GUNS_DEVICE" --timeout 20 \
        --json-output "$out/device.json" >/dev/null
    python3 - "$out/device.json" "$GUNS_BUNDLE" <<'PY'
import json, sys
apps = json.load(open(sys.argv[1]))["result"]["apps"]
app, = [a for a in apps if a["bundleIdentifier"] == sys.argv[2] and a["name"] == "Guns Only" and a["builtByDeveloper"]]
print(int(app["bundleVersion"]), app["version"])
PY
}
read -r before version < <(installed)
build=$((before + 1))
echo "Updating Guns Only from $before to $build"
xcodebuild -project apps/apple/GunsOnly.xcodeproj -scheme "Guns Only iPhone" -configuration Release \
    -sdk iphoneos -destination generic/platform=iOS -derivedDataPath "$out" \
    DEVELOPMENT_TEAM="$DEVELOPMENT_TEAM" PRODUCT_BUNDLE_IDENTIFIER="$GUNS_BUNDLE" \
    MARKETING_VERSION="$version" CURRENT_PROJECT_VERSION="$build" -allowProvisioningUpdates build
app="$out/Build/Products/Release-iphoneos/Guns Only.app"
codesign --verify --deep --strict "$app"
test "$(plutil -extract CFBundleIdentifier raw "$app/Info.plist")" = "$GUNS_BUNDLE"
test "$(plutil -extract CFBundleVersion raw "$app/Info.plist")" = "$build"
test -s "$app/Assets.car" && test -s "$app/apron.html" || exit 1
test "$(installed)" = "$before $version" || { echo "Installed build changed during compilation." >&2; exit 1; }
xcrun devicectl device install app --device "$GUNS_DEVICE" --timeout 150 "$app"
test "$(installed)" = "$build $version"
echo "Verified Guns Only $version build $build"
