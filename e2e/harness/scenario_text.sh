#!/usr/bin/env bash
# Text navigation and editing with the real binary. Runs inside session.sh --wm.
# usage: FIXTURE=gtk3|gtk4|qt6 scenario_text.sh [echo mode]
set -u
# Types keys and starts programs: only ever inside the isolated session.
[ -n "${AURI_E2E_ROOT:-}" ] || { echo "$0: not inside the isolated session (use e2e/harness/session.sh)" >&2; exit 97; }
{ [ "${DISPLAY:-}" != ":0" ] || [ "${AURI_E2E_ALLOW_DISPLAY0:-0}" = 1 ]; } || { echo "$0: refusing to use display :0" >&2; exit 97; }
# Wait for a process to end, but not forever: one that does not end is killed and reported.
await_exit() { local n=0; while kill -0 "$1" 2>/dev/null && [ "$n" -lt 150 ]; do sleep 0.1; n=$((n+1)); done
  if kill -0 "$1" 2>/dev/null; then echo "$0: process $1 did not exit within 15 seconds; killing it" >&2; kill -9 "$1"; fi; wait "$1"; }
E="$(cd "$(dirname "$0")/.." && pwd)"; AURI="${AURI_BIN:-$E/../target/release/auri}"; OUT="$E/results"; mkdir -p "$OUT"
F="${FIXTURE:-gtk3}"; ECHO="${1:-characters}"; NAME="${AURI_E2E_NAME:-text_${F}_${ECHO}}"
SOCK="$("$E/harness/speechd/start.sh")" && [ -n "$SOCK" ] || { echo "$0: no private speech server" >&2; exit 97; }
python3 "$E/fixtures/${F}_form.py" >/dev/null 2>&1 & A=$!; sleep 3
"$AURI" run --speech-socket "$SOCK" --speech-module espeak-ng --no-autospawn --sound recording ${AURI_ECHO_ARGS:---echo $ECHO} --transcript "$OUT/$NAME.transcript" --stats-file "$OUT/$NAME.stats.json" --log-level "${AURI_LOG:-warn}" 2>"$OUT/$NAME.log" & AURI_PID=$!; sleep 2
key() { xdotool key "$1"; sleep "${2:-0.7}"; }
chord() { xdotool keydown Insert; sleep 0.05; shift 0; for k in "$@"; do xdotool key "$k"; sleep 0.08; done; xdotool keyup Insert; sleep 0.9; }
# --- single-line field (focus starts in Name, content selected)
key End
key x; key space; key BackSpace; key BackSpace      # typing echo, then what Backspace removed
key Left; key ctrl+Left                              # character, word
key shift+Right; key shift+Right; key shift+Left     # selection grows, shrinks
key Home
chord Up                                             # read current line
chord Up Up                                          # twice: spelled
chord Tab                                            # report focus
key End; key ctrl+BackSpace                          # the word removed
# --- password field: typed and removed characters, navigation
key Tab
key z; key q; key BackSpace; key Left; key Home
chord Up
chord Tab
key End; key m; key n; key ctrl+BackSpace            # how many characters went
# --- multi-line field
key Tab; key Tab; key Tab
key ctrl+Home; key Down; key ctrl+Right; key End; key Up
key ctrl+Home
for i in 1 2 3 4 5 6; do key ctrl+Right; done        # by word over punctuation and a line end: nothing twice, nothing skipped
key ctrl+Left; key ctrl+Left
key ctrl+Home
chord Down; sleep 4                                  # say all to the end
chord Down; sleep 0.3; key Left 1.5                  # say all again, interrupted by a key
kill -TERM $AURI_PID; await_exit $AURI_PID; echo "auri exit code: $?"
kill $A 2>/dev/null
kill "$(cat "$XDG_RUNTIME_DIR/spd.bgpid")" 2>/dev/null
