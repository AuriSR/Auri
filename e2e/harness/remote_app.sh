#!/usr/bin/env bash
# The application of a Remote Access scenario: the peer of e2e/harness/remote_peer.py,
# started before Auri joins it, and the GTK 3 window of widgets.
# usage: remote_app.sh <name> <port> <key> [peer arguments...]  (ROLE, KEY_DELAY pass on to the peer)
[ -n "${AURI_E2E_ROOT:-}" ] || { echo "not isolated" >&2; exit 97; }
E="$(cd "$(dirname "$0")/.." && pwd)"
name="$1" port="$2" key="$3"; shift 3
python3 "$E/harness/remote_peer.py" "$port" "$key" "$E/results/${name}_peer.transcript" "$@" >/dev/null 2>&1 &
exec python3 "$E/fixtures/gtk3_widgets.py"
