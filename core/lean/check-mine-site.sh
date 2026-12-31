#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../../flight-core"
lean ../core/lean/MineContract.lean
lean --run ../core/lean/MineSite.lean | diff -u ../core/lean/vectors/mine-site.txt -
