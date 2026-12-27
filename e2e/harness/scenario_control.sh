#!/usr/bin/env bash
# The control socket and the subcommands that use it, with the real binary and
# a real application. Runs inside session.sh --wm.
# usage: scenario_control.sh <off|observe|control>
set -u
# Types keys and starts programs: only ever inside the isolated session.
[ -n "${AURI_E2E_ROOT:-}" ] || { echo "$0: not inside the isolated session (use e2e/harness/session.sh)" >&2; exit 97; }
{ [ "${DISPLAY:-}" != ":0" ] || [ "${AURI_E2E_ALLOW_DISPLAY0:-0}" = 1 ]; } || { echo "$0: refusing to use display :0" >&2; exit 97; }
# Wait for a process to end, but not forever: one that does not end is killed and reported.
await_exit() { local n=0; while kill -0 "$1" 2>/dev/null && [ "$n" -lt 150 ]; do sleep 0.1; n=$((n+1)); done
  if kill -0 "$1" 2>/dev/null; then echo "$0: process $1 did not exit within 15 seconds; killing it" >&2; kill -9 "$1"; fi; wait "$1"; }
E="$(cd "$(dirname "$0")/.." && pwd)"; AURI="${AURI_BIN:-$E/../target/release/auri}"; OUT="$E/results"; mkdir -p "$OUT"
LEVEL="${1:-control}"; NAME="control_$LEVEL"
SOCK="$("$E/harness/speechd/start.sh")" && [ -n "$SOCK" ] || { echo "$0: no private speech server" >&2; exit 97; }
python3 "$E/fixtures/gtk3_form.py" >/dev/null 2>&1 & A=$!; sleep 3
"$AURI" run --speech-socket "$SOCK" --speech-module espeak-ng --no-autospawn --sound recording --automation "$LEVEL" --transcript "$OUT/$NAME.transcript" --stats-file "$OUT/$NAME.stats.json" --log-level info 2>"$OUT/$NAME.log" & AURI_PID=$!
# No sleeps from here on where Auri itself can say when it is done.
for i in $(seq 100); do "$AURI" status >/dev/null 2>&1 && break; sleep 0.05; done
# Show a client's output and exit code; sequence numbers are left out of the comparison.
try() { echo "\$ auri $*"; "$AURI" "$@" 2>&1 | sed -E 's/^[0-9]+: /: /'; echo "exit ${PIPESTATUS[0]}"; }
S="$XDG_RUNTIME_DIR/auri/control.sock"
echo "socket mode $(stat -c %a "$S"), directory mode $(stat -c %a "$(dirname "$S")")"
try wait settled --timeout 10s --speech-finished
try status | sed -E 's/^Up for .*/Up for a while./'
try automation status
try command describe read.line
try command run read.focus
xdotool key Tab
try wait settled
try output --limit 50
try command run read.line                                # focus is in the password field: its content never leaves Auri
try command run read.window-title --repeat 2
try command run no.such
if [ "$LEVEL" = off ]; then
  # A script written for Orca speaks through Auri, whatever automation allows; what is Orca's own is refused.
  orca() { echo "\$ gdbus $1.$2"; gdbus call --session --dest "$1" --object-path "/${1//.//}" --method "$1.$2" "${@:3}" 2>&1 | sed -E 's/^Error: GDBus.Error://'; }
  orca org.gnome.Orca.Service PresentMessage 'Hello from a script'
  orca org.gnome.Orca1.Service SpeakMessage 'And from Orca 51 on'
  orca org.gnome.Orca1.Service Quit
fi
if [ "$LEVEL" = control ]; then
  # Followed output arrives while it happens and ends when Auri stops.
  LAST="$("$AURI" status --json | sed -E 's/.*"last_output":([0-9]+).*/\1/')"
  "$AURI" output --since "$LAST" --follow > "$OUT/$NAME.follow" 2>&1 & FOLLOW=$!
  xdotool key Tab
  "$AURI" wait settled >/dev/null
  "$AURI" command run read.focus >/dev/null
  "$AURI" wait settled >/dev/null
fi
try quit
await_exit $AURI_PID; echo "auri exit code: $?"
if [ "$LEVEL" = control ]; then await_exit $FOLLOW; echo "follow exit code: $?"; echo "followed:"; sed -E 's/^[0-9]+: /: /' "$OUT/$NAME.follow"; fi
try status
[ -e "$S" ] && echo "socket left behind" || echo "socket removed"
kill $A 2>/dev/null
kill "$(cat "$XDG_RUNTIME_DIR/spd.bgpid")" 2>/dev/null
