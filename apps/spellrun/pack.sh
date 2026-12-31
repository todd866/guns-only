#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$1"
cp "$here"/{index.html,game.mjs,pilot.mjs,helmet.mjs,stride.mjs,scene.mjs,race.mjs} "$1/"
vendor="$here/../../web/wwwroot/vendor"
cp "$vendor/three.module.js" "$1/"
cp "$vendor/three/LICENSE" "$1/three-LICENSE.txt"
cp "$here/char_pilot.glb" "$here"/../../core/assets/models/{f15_lod1.glb,f15_color.webp,f15_detail.webp} "$1/"
