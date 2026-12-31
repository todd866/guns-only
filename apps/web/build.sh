#!/bin/bash
# Builds the web page into a folder that can be served as it is.
#
#   build.sh OUT [RELEASE_PROFILE]
#
# Needs Rust with wasm32-unknown-unknown, the wasm-bindgen program of the version in core/Cargo.lock, and
# Python with numpy, pillow and zstandard.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
core="$here/../../core"
mkdir -p "$1/play"
site=$(cd "$1" && pwd)
out="$site/play"
profile=${2:-web}
python=${PYTHON:-python3}

wanted=$(sed -n '/^name = "wasm-bindgen"$/{n;s/version = "\(.*\)"/\1/p;}' "$core/Cargo.lock")
if [ "$(wasm-bindgen --version 2>/dev/null)" != "wasm-bindgen $wanted" ]; then
    echo "error: this needs wasm-bindgen $wanted: cargo install wasm-bindgen-cli --locked --version $wanted" >&2
    exit 1
fi

(cd "$core" && cargo build --locked --profile "$profile" --package guns-web --package guns-worklet --target wasm32-unknown-unknown)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
wasm-bindgen --target web --no-typescript --remove-name-section --out-name guns --out-dir "$work/code" \
    "$core/target/wasm32-unknown-unknown/$profile/guns_web.wasm"

rm -rf "${out:?}"/data "${out:?}"/code-*
"$python" "$here/pack.py" "$core/assets" "$out" "$work/code/guns_bg.wasm" "$core/target/wasm32-unknown-unknown/$profile/guns_worklet.wasm"
rm "$work/code/guns_bg.wasm"
cp "$here"/{main,files,controls,opener,phone,pipelines,pose-worker,sound,tilt,tracking,unsqueeze,worker,worklet}.js "$work/code/"
{ printf 'export const FILES = '; cat "$out/files.json"; } >"$work/code/manifest.js"
rm "$out/files.json"

# Named after its contents, so that a browser never runs scripts of two different builds together.
name=code-$(cat "$work"/code/* | sha256sum | cut -c 1-12)
mv "$work/code" "$out/$name"
sed "s/CODE/$name/" "$here/index.html" >"$site/index.html"
cp "$here/service-worker.js" "$site/"
cp "$core/assets/world/ATTRIBUTION.md" "$out/data/"
cp "$core/assets/sound/SOURCES.md" "$out/data/SOUND-SOURCES.md"
"$python" "$here/vision.py" "$out/vision-v1"
du -sh "$site"
bash "$here/../spellrun/pack.sh" "$site/karts"
