#!/bin/bash
# Run once as the operator of md3-vps. Installs a site-specific pull service.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="/opt/homebrew/bin:/usr/local/bin:$PATH"
umask 077
mkdir -p .cache/flight
log=$(mktemp "$PWD/.cache/flight/setup.XXXXXXXX")
echo "Report: $log"
exec > >(tee "$log") 2>&1
remote() {
  ssh -T -o BatchMode=yes -o StrictHostKeyChecking=yes -o ConnectTimeout=10 md3-vps "$@"
}
echo "Checking md3-sin1 and the existing document root..."
state=$(remote 'set -eu
test "$(hostname -s)" = md3-sin1
systemctl is-active --quiet guns-only-web
systemctl is-active --quiet caddy
test "$(systemctl show guns-only-web -p WorkingDirectory --value)" = /srv/sites/guns-only
cd /srv/sites/guns-only
test -f wwwroot/rc/index.html
test -d wwwroot && test ! -L wwwroot
if ! runuser -u sites -- test -w .; then echo "sites cannot exchange directories under $PWD" >&2; exit 1; fi
if test -f wwwroot/flight-build.json; then echo deployed; else echo bootstrap; fi')
echo "Installing the flight updater and timer. GitHub receives no SSH key."
# Only the local, reviewed updater is installed as executable logic. Releases contain data.
{
  cat <<'SETUP'
set -eu
umask 022
dst=/usr/local/lib/guns-only-flight
install -d -o root -g root -m 0755 "$dst"
SETUP
  for module in activate_flight.py pull_flight.py; do
    printf "cat >\"\$dst/%s.new\" <<'MODULE'\n" "$module"
    cat "tools/release/$module"
    printf "\nMODULE\n"
    printf 'mv "$dst/%s.new" "$dst/%s"\n' "$module" "$module"
  done
  cat <<'SETUP'
cat >/etc/systemd/system/guns-only-flight-update.service <<'SERVICE'
[Unit]
Description=Install verified Guns Only flight releases
After=network-online.target guns-only-web.service caddy.service
[Service]
Type=oneshot
User=sites
ExecStart=/usr/bin/python3 -IBu /usr/local/lib/guns-only-flight/pull_flight.py
TimeoutStartSec=20min
UMask=0022
NoNewPrivileges=yes
ProtectSystem=strict
ReadWritePaths=/srv/sites/guns-only
ProtectHome=yes
PrivateTmp=yes
PrivateDevices=yes
ProtectKernelTunables=yes
ProtectControlGroups=yes
RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX
CapabilityBoundingSet=
SERVICE
cat >/etc/systemd/system/guns-only-flight-update.timer <<'TIMER'
[Unit]
Description=Check for verified flight releases every five minutes
[Timer]
OnActiveSec=5min
OnUnitInactiveSec=5min
RandomizedDelaySec=15s
[Install]
WantedBy=timers.target
TIMER
systemd-analyze verify guns-only-flight-update.service guns-only-flight-update.timer
systemctl daemon-reload
systemctl enable --now guns-only-flight-update.timer
systemctl is-active guns-only-flight-update.timer
SETUP
} | remote 'bash -se'
echo "Automatic updates enabled."
failed=0
remote 'systemctl start guns-only-flight-update.service || { journalctl -u guns-only-flight-update.service --no-pager -n 20; exit 1; }' || failed=1
if [[ "$state" == bootstrap ]] && remote 'test ! -f /srv/sites/guns-only/wwwroot/flight-build.json'; then
  echo "No automated build available yet. Seeding the verified build 448."
  bash bin/Deploy-Flight.command
fi
remote 'systemctl list-timers guns-only-flight-update.timer --no-pager; cat /srv/sites/guns-only/wwwroot/flight-build.json'
if [[ "$failed" == 1 ]]; then
  echo "Timer installed, but the first update check failed. It will retry in five minutes."
  exit 1
fi
echo "Done. Future main releases update automatically."
