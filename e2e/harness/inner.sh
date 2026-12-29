#!/usr/bin/env bash
# Runs inside the private session bus created by session.sh.
set -uo pipefail
# Starts servers and cleans up by path: only ever inside the session that session.sh made.
[ -n "${AURI_E2E_ROOT:-}" ] || { echo "$0: not inside the isolated session (use e2e/harness/session.sh)" >&2; exit 97; }
PIDS=()
cleanup() { for p in "${PIDS[@]:-}"; do kill "$p" 2>/dev/null; done; sleep 0.2
            for p in "${PIDS[@]:-}"; do kill -9 "$p" 2>/dev/null; done
            # a document portal activated on the private bus may leave a FUSE mount behind
            fusermount3 -u "$XDG_RUNTIME_DIR/doc" 2>/dev/null || fusermount -u "$XDG_RUNTIME_DIR/doc" 2>/dev/null
            pkill -f "$AURI_E2E_ROOT" 2>/dev/null
            [ "${AURI_E2E_KEEP:-0}" = 1 ] || rm -rf "$AURI_E2E_ROOT" 2>/dev/null; }
trap cleanup EXIT
Xvfb -displayfd 3 -screen 0 1280x1024x24 -nolisten tcp 3>"$XDG_RUNTIME_DIR/display" 2>"$XDG_RUNTIME_DIR/xvfb.log" &
PIDS+=($!)
for i in $(seq 100); do [ -s "$XDG_RUNTIME_DIR/display" ] && break; sleep 0.05; done
export DISPLAY=":$(cat "$XDG_RUNTIME_DIR/display")"
[ "$DISPLAY" = ":0" ] && [ "${AURI_E2E_ALLOW_DISPLAY0:-0}" != 1 ] && { echo "refusing to use :0" >&2; exit 97; }
if [ "$AURI_E2E_WM" = 1 ]; then
  i3 -c "$AURI_E2E_HARNESS/${AURI_E2E_I3:-i3.conf}" >"$XDG_RUNTIME_DIR/i3.log" 2>&1 & PIDS+=($!); sleep 0.5
fi
if [ "$AURI_E2E_A11Y" = 1 ]; then
  /usr/lib/at-spi-bus-launcher --launch-immediately >"$XDG_RUNTIME_DIR/a11y.log" 2>&1 & PIDS+=($!)
  for i in $(seq 100); do
    busctl --user call org.a11y.Bus /org/a11y/bus org.a11y.Bus GetAddress >/dev/null 2>&1 && break; sleep 0.05; done
  export AURI_E2E_A11Y_ADDR="$(busctl --user call org.a11y.Bus /org/a11y/bus org.a11y.Bus GetAddress | cut -d'"' -f2)"
  # The launcher's bus cannot service-activate the registry without systemd in
  # this private session, so start the registry daemon explicitly.
  /usr/lib/at-spi2-registryd >"$XDG_RUNTIME_DIR/registryd.log" 2>&1 & PIDS+=($!)
  for i in $(seq 100); do
    busctl --address="$AURI_E2E_A11Y_ADDR" status org.a11y.atspi.Registry >/dev/null 2>&1 && break; sleep 0.05; done
fi
"$@"; RC=$?
exit $RC
