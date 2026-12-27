#!/usr/bin/env bash
# Record what an application reports while keys are pressed, without Auri.
# Runs inside session.sh --wm:
#   e2e/harness/session.sh --wm -- e2e/harness/probe/probe.sh <name> <steps file> -- <application command...>
# Writes e2e/results/probe_<name>.events (every accessibility event, with a
# "### step" line before the keys of each step) and, with DUMP=1,
# e2e/results/probe_<name>.tree (the accessibility tree after the last step).
# The steps file is the one scenario_steps.sh uses.
#
# Chromium-family applications build their tree only when an assistive
# technology asks: with AURI_TOO=1 a silent Auri runs beside the recorder.
set -u
[ -n "${AURI_E2E_ROOT:-}" ] || { echo "$0: not inside the isolated session (use e2e/harness/session.sh)" >&2; exit 97; }
{ [ "${DISPLAY:-}" != ":0" ] || [ "${AURI_E2E_ALLOW_DISPLAY0:-0}" = 1 ]; } || { echo "$0: refusing to use display :0" >&2; exit 97; }
NAME="$1"; STEPS="$2"; shift 3
H="$(cd "$(dirname "$0")" && pwd)"; E="$H/../.."; OUT="$E/results"; mkdir -p "$OUT"
LOG="$OUT/probe_$NAME.events"; : > "$LOG"
AURI_PID=
if [ "${AURI_TOO:-0}" = 1 ]; then
  "${AURI_BIN:-$E/../target/release/auri}" run --speech recording --transcript "$OUT/probe_$NAME.transcript" --log-level warn 2>"$OUT/probe_$NAME.log" & AURI_PID=$!
  sleep 2
fi
python3 "$H/watch_events.py" >> "$LOG" 2>&1 & WATCH=$!
sleep 1.5
"$@" > "$XDG_RUNTIME_DIR/app.log" 2>&1 & APP=$!
sleep "${APP_START_DELAY:-3}"
[ -n "${PRE_KEYS:-}" ] && { eval "$PRE_KEYS"; sleep 0.8; }
while IFS='|' read -r label keys; do
  case "$label" in ''|'#'*) continue;; esac
  echo "### $label   [$keys]" >> "$LOG"
  for k in $keys; do xdotool key "$k"; sleep "${KEY_DELAY:-0.5}"; done
done < "$STEPS"
sleep 0.5
[ "${DUMP:-0}" = 1 ] && python3 "$H/dump_tree.py" "" 14 > "$OUT/probe_$NAME.tree" 2>&1
[ -n "$AURI_PID" ] && { kill -TERM "$AURI_PID"; wait "$AURI_PID"; }
kill "$WATCH" "$APP" 2>/dev/null; pkill -f "$HOME/browser-profile" 2>/dev/null
exit 0
