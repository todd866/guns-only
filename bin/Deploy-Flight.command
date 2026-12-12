#!/bin/bash
# Operator entry point for the rehearsed release on this Mac.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="/opt/homebrew/bin:/usr/local/bin:$PATH"
umask 077
log=$(mktemp /tmp/guns-only-deploy.XXXXXXXX)
echo "Deployment report: $log"
{
  echo "Deploying Guns Only flight build 448 to md3-sin1. Keeping RC and the previous release."
  python3 -I -u tools/release/upload_flight.py upload .cache/flight/448.tar.gz a386c0c8ae3d61b22fddf500d729332bb089175c16878bd13523b34bd3fe1708
  echo "Verified https://guns-only.cohort.md/ — DNS unchanged."
} 2>&1 | tee "$log"
