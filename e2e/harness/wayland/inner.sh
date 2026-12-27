#!/usr/bin/env bash
# Runs inside the private session bus created by wayland/session.sh.
set -uo pipefail
[ -n "${AURI_E2E_ROOT:-}" ] || { echo "$0: not inside the isolated session (use e2e/harness/wayland/session.sh)" >&2; exit 97; }
PIDS=()
cleanup() { for p in "${PIDS[@]:-}"; do kill "$p" 2>/dev/null; done; sleep 0.2
            for p in "${PIDS[@]:-}"; do kill -9 "$p" 2>/dev/null; done
            fusermount3 -u "$XDG_RUNTIME_DIR/doc" 2>/dev/null || fusermount -u "$XDG_RUNTIME_DIR/doc" 2>/dev/null
            pkill -f "$AURI_E2E_ROOT" 2>/dev/null
            [ "${AURI_E2E_KEEP:-0}" = 1 ] || rm -rf "$AURI_E2E_ROOT" 2>/dev/null; }
trap cleanup EXIT
# The desktop's own helpers stay out: see quiet_bus.py.
python3 "$AURI_E2E_HARNESS/quiet_bus.py" >"$XDG_RUNTIME_DIR/quiet.log" 2>&1 & PIDS+=($!)
for i in $(seq 100); do grep -q '^ready' "$XDG_RUNTIME_DIR/quiet.log" 2>/dev/null && break; sleep 0.05; done
# The accessibility bus and its registry, as the X11 session starts them.
/usr/lib/at-spi-bus-launcher --launch-immediately >"$XDG_RUNTIME_DIR/a11y.log" 2>&1 & PIDS+=($!)
for i in $(seq 100); do busctl --user call org.a11y.Bus /org/a11y/bus org.a11y.Bus GetAddress >/dev/null 2>&1 && break; sleep 0.05; done
export AURI_E2E_A11Y_ADDR="$(busctl --user call org.a11y.Bus /org/a11y/bus org.a11y.Bus GetAddress | cut -d'"' -f2)"
/usr/lib/at-spi2-registryd >"$XDG_RUNTIME_DIR/registryd.log" 2>&1 & PIDS+=($!)
for i in $(seq 100); do busctl --address="$AURI_E2E_A11Y_ADDR" status org.a11y.atspi.Registry >/dev/null 2>&1 && break; sleep 0.05; done
# The compositor: no screen, no input device, no X server.
mutter --headless --wayland --no-x11 --wayland-display=wayland-auri-e2e --virtual-monitor 1280x1024 >"$XDG_RUNTIME_DIR/mutter.log" 2>&1 & PIDS+=($!)
for i in $(seq 100); do [ -S "$XDG_RUNTIME_DIR/wayland-auri-e2e" ] && break; sleep 0.1; done
[ -S "$XDG_RUNTIME_DIR/wayland-auri-e2e" ] || { echo "$0: the compositor did not start (see $XDG_RUNTIME_DIR/mutter.log)" >&2; tail -5 "$XDG_RUNTIME_DIR/mutter.log" >&2; exit 98; }
export WAYLAND_DISPLAY=wayland-auri-e2e
# The test helper, and the bridge from what it types to the compositor.
export AURI_INPUTD_SOCKET="$XDG_RUNTIME_DIR/auri-inputd.sock" AURI_E2E_BENCH="$XDG_RUNTIME_DIR/auri-inputd-bench.sock"
"$AURI_E2E_BENCH_BIN" --socket "$AURI_INPUTD_SOCKET" --bench "$AURI_E2E_BENCH" --settle-ms 100 >"$XDG_RUNTIME_DIR/inputd.log" 2>&1 & PIDS+=($!)
for i in $(seq 100); do [ -S "$AURI_INPUTD_SOCKET" ] && [ -S "$AURI_E2E_BENCH" ] && break; sleep 0.05; done
[ -S "$AURI_E2E_BENCH" ] || { echo "$0: the test helper did not start (see $XDG_RUNTIME_DIR/inputd.log)" >&2; tail -5 "$XDG_RUNTIME_DIR/inputd.log" >&2; exit 98; }
python3 "$AURI_E2E_HARNESS/keys_to_compositor.py" "$AURI_E2E_BENCH" >"$XDG_RUNTIME_DIR/keys.log" 2>&1 & PIDS+=($!)
for i in $(seq 100); do grep -q '^ready' "$XDG_RUNTIME_DIR/keys.log" 2>/dev/null && break; sleep 0.05; done
grep -q '^ready' "$XDG_RUNTIME_DIR/keys.log" || { echo "$0: the compositor takes no keys (see $XDG_RUNTIME_DIR/keys.log)" >&2; cat "$XDG_RUNTIME_DIR/keys.log" >&2; exit 98; }
"$@"; RC=$?
exit $RC
