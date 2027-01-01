#!/usr/bin/env bash
set -euo pipefail

# Hosted runners run as a system service. Give snapd a user session to track.
sudo systemctl start "user@$(id -u).service"
export XDG_RUNTIME_DIR="/run/user/$(id -u)"
export DBUS_SESSION_BUS_ADDRESS="unix:path=$XDG_RUNTIME_DIR/bus"
systemctl --user show-environment > /dev/null

GDK_BACKEND=x11 GSK_RENDERER=cairo xvfb-run -a -s '-screen 0 1280x800x24 -ac' \
  bash scripts/check-linux-startup.sh systemd-run --user --scope --quiet snap run bellbird
