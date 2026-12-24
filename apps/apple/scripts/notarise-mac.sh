#!/bin/zsh
# Signs a finished Mac app with a Developer ID, has Apple notarise it, staples the ticket on and checks it as a download would
# be. It publishes nothing and installs nothing.
#   GUNS_NOTARY_PROFILE=NAME apps/apple/scripts/notarise-mac.sh Guns-Only-Mac.zip FOLDER
# NAME is a profile already kept in the keychain by `xcrun notarytool store-credentials`. The identity is the one Developer ID
# Application certificate in the keychain, or GUNS_SIGN_IDENTITY. Neither is ever written here or printed.
set -euo pipefail
[[ $# == 2 && -f "$1" ]] || { echo "usage: notarise-mac.sh ZIP FOLDER" >&2; exit 2; }
: "${GUNS_NOTARY_PROFILE:?the name of a notary profile in the keychain}"
FROM="${1:A}"; OUT="${2:A}"; APPNAME="Guns Only.app"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/guns-notarise.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT
IDENTITY="${GUNS_SIGN_IDENTITY:-$(security find-identity -v -p codesigning | awk '/Developer ID Application/ { print $2; exit }')}"
[[ -n "$IDENTITY" ]] || { echo "no Developer ID Application certificate in the keychain" >&2; exit 1; }

ditto -x -k "$FROM" "$WORK/in"
APP="$WORK/in/$APPNAME"
[[ -d "$APP" ]] || { echo "there is no $APPNAME in it" >&2; exit 1; }
xattr -cr "$APP"

echo "== sign"
# What is inside it first, then the app itself, each with the hardened runtime and Apple's time.
find "$APP/Contents" \( -name '*.framework' -o -name '*.dylib' -o -name '*.appex' -o -name '*.xpc' \) -prune -print0 |
  while IFS= read -r -d '' part; do codesign --force --options runtime --timestamp --sign "$IDENTITY" "$part" 2>/dev/null; done
codesign --force --options runtime --timestamp --sign "$IDENTITY" "$APP" 2>/dev/null
codesign --verify --deep --strict "$APP"

echo "== notarise"
ditto -c -k --keepParent "$APP" "$WORK/upload.zip"
xcrun notarytool submit "$WORK/upload.zip" --keychain-profile "$GUNS_NOTARY_PROFILE" --wait --output-format json > "$WORK/notary.json"
STATUS="$(plutil -extract status raw -o - "$WORK/notary.json")"
if [[ "$STATUS" != Accepted ]]; then
  echo "Apple says: $STATUS" >&2
  xcrun notarytool log "$(plutil -extract id raw -o - "$WORK/notary.json")" --keychain-profile "$GUNS_NOTARY_PROFILE" >&2 || true
  exit 1
fi
xcrun stapler staple "$APP" > /dev/null
xcrun stapler validate "$APP" > /dev/null

echo "== as somebody would get it"
mkdir -p "$OUT"
[[ ! -e "$OUT/Guns-Only-Mac.zip" ]] || { echo "$OUT/Guns-Only-Mac.zip is there already" >&2; exit 1; }
ditto -c -k --keepParent "$APP" "$WORK/Guns-Only-Mac.zip"
ditto -x -k "$WORK/Guns-Only-Mac.zip" "$WORK/got"
xattr -w com.apple.quarantine "0081;$(printf %x "$(date +%s)");Safari;" "$WORK/got/$APPNAME"
spctl --assess --type execute "$WORK/got/$APPNAME"
xcrun stapler validate "$WORK/got/$APPNAME" > /dev/null
mv "$WORK/Guns-Only-Mac.zip" "$OUT/"
shasum -a 256 "$OUT/Guns-Only-Mac.zip" | awk '{ print $1 }' > "$OUT/Guns-Only-Mac.zip.sha256"
echo "ready: $OUT/Guns-Only-Mac.zip"
