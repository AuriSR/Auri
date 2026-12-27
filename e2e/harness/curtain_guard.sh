#!/usr/bin/env bash
# The Screen Curtain outlives no Auri: killed with it up, its guard shows the
# screen again; both killed, the next Auri does, from the record they left.
# Prints what the gamma ramps are at each point. Runs inside session.sh.
set -u
[ -n "${AURI_E2E_ROOT:-}" ] || { echo "$0: not inside the isolated session" >&2; exit 97; }
E="$(cd "$(dirname "$0")/.." && pwd)"; AURI="${AURI_BIN:-$E/../target/release/auri}"
CFG="$XDG_RUNTIME_DIR/curtain.toml"; printf '[screen_curtain]\nenabled = true\n' > "$CFG"
xrandr --output screen --gamma 1:1:1
start() { "$AURI" run --speech recording --no-interface --config "$1" 2>/dev/null & AURI_PID=$!; sleep 4; }
start "$CFG"; python3 "$E/harness/gamma.py" "started with the curtain on:"
kill -9 "$AURI_PID"; wait "$AURI_PID" 2>/dev/null; sleep 1
python3 "$E/harness/gamma.py" "Auri killed:"
start "$CFG"; python3 "$E/harness/gamma.py" "started again:"
# Its guard only (the guard's parent is this Auri), never one of another session.
pkill -9 -P "$AURI_PID" -f "curtain-guard"; kill -9 "$AURI_PID"; wait "$AURI_PID" 2>/dev/null; sleep 1
python3 "$E/harness/gamma.py" "Auri and its guard killed:"
printf '[screen_curtain]\nenabled = false\n' > "$CFG"; start "$CFG"
python3 "$E/harness/gamma.py" "the next Auri, without the curtain:"
# An Auri that does not end on TERM is killed after 15 seconds, not waited for forever.
kill -TERM "$AURI_PID"; n=0; while kill -0 "$AURI_PID" 2>/dev/null && [ "$n" -lt 150 ]; do sleep 0.1; n=$((n+1)); done
if kill -0 "$AURI_PID" 2>/dev/null; then echo "$0: Auri did not exit within 15 seconds; killing it" >&2; kill -9 "$AURI_PID"; fi
wait "$AURI_PID" 2>/dev/null
