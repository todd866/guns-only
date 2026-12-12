#!/bin/sh
# Read-only operator check. No config, credentials or request logs in the report.
set -eu
umask 077
report=$(mktemp /tmp/guns-only-inspection.XXXXXXXX)
echo "Read-only check of md3-vps. Local report saved at $report"
if ssh -o BatchMode=yes -o StrictHostKeyChecking=yes -o ConnectTimeout=8 md3-vps 'sh -s' >"$report" 2>&1 <<'REMOTE'
set -eu
hostname
for unit in caddy guns-only-web; do
    systemctl show "$unit" -p Id -p ActiveState -p WorkingDirectory -p User
done
cd /srv/sites/guns-only
df -h .
command -v python3 rsync
python3 -V
for p in wwwroot wwwroot/rc wwwroot/_framework wwwroot/api/build-info wwwroot/index.html; do
    stat -c '%n %F %a %U' "$p" || true
done
find wwwroot -maxdepth 1 -type d -printf '%f\n'
find wwwroot -name '*.jsonl' -printf 'Found data file under static root\n' -quit
if grep -q '__RELEASE_BUILD__' wwwroot/index.html; then echo "Unpublished shell"; fi
if test -d wwwroot/rc; then du -sh wwwroot/rc; fi
REMOTE
then
    cat "$report"
    echo "Inspection complete. No changes made."
else
    cat "$report"
    echo "Inspection failed. No changes made."
    exit 1
fi
