#!/usr/bin/env bash
# Makes the map from its sources. Usage: make.sh FOLDER
# FOLDER is for everything that is fetched and made, and belongs outside the repository. See README.md.
set -euo pipefail
[ $# = 1 ] || { sed -n '2,3s/^# //p' "$0"; exit 2; }
here=$(cd "$(dirname "$0")" && pwd)
export PYTHONDONTWRITEBYTECODE=1
mkdir -p "$1/out"
cd "$1"
if [ ! -x venv/bin/python ]; then
	"${PYTHON:-python3}" -m venv venv
	venv/bin/python -m pip install --quiet -r "$here/requirements.txt"
fi
step() {
	echo "--- $*"
	venv/bin/python "$here/$1.py" "${@:2}"
}
step fetch "$here/sources.tsv"
step read_osm
step warp near
step warp photo
step warp far
step roads
step cover
step ground
step pack_ground
step towns
step runways
step compare "$here/../../../core/assets/world"
