#!/usr/bin/env bash
set -euo pipefail

# Run inside an X display and a D-Bus session (see the package workflow).
if (( $# == 0 )); then
  echo "Usage: check-linux-startup.sh COMMAND [ARG ...]" >&2
  exit 2
fi

log=$(mktemp)
"$@" >"$log" 2>&1 &
pid=$!
cleanup() {
  kill "$pid" 2>/dev/null || true
  wait "$pid" 2>/dev/null || true
  rm -f "$log"
}
trap cleanup EXIT

for attempt in {1..60}; do
  if xdotool search --onlyvisible --name '^Bellbird$' >/dev/null 2>&1; then
    echo "Bellbird window opened successfully"
    exit 0
  fi
  if ! kill -0 "$pid" 2>/dev/null; then
    break
  fi
  sleep 1
done
echo "Bellbird did not open a window" >&2
cat "$log" >&2
exit 1
