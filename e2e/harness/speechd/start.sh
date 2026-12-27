#!/usr/bin/env bash
# Start the private silent speech server; prints the socket path. Must run inside session.sh.
set -eu
[ -n "${AURI_E2E_ROOT:-}" ] || { echo "not in isolated session" >&2; exit 97; }
H="$(cd "$(dirname "$0")" && pwd)"
S="$XDG_RUNTIME_DIR/auri-speechd.sock"; mkdir -p "$XDG_RUNTIME_DIR/spd-log"
speech-dispatcher -s -c unix_socket -S "$S" -C "$H" -L "$XDG_RUNTIME_DIR/spd-log" -t 0 -P "$XDG_RUNTIME_DIR/spd.pid" >"$XDG_RUNTIME_DIR/spd.out" 2>&1 &
echo $! > "$XDG_RUNTIME_DIR/spd.bgpid"
for i in $(seq 100); do [ -S "$S" ] && break; sleep 0.05; done
# No socket, no server: the caller must not go on and let Auri start the user's own.
[ -S "$S" ] || { echo "$0: the private speech server did not start (see $XDG_RUNTIME_DIR/spd.out)" >&2; exit 98; }
echo "$S"
