#!/usr/bin/env bash
# Keyboard commands with the real binary. Runs inside session.sh --wm.
# usage: scenario_keys.sh <commands|capslock|killed>
set -u
# Types keys and starts programs: only ever inside the isolated session.
[ -n "${AURI_E2E_ROOT:-}" ] || { echo "$0: not inside the isolated session (use e2e/harness/session.sh)" >&2; exit 97; }
{ [ "${DISPLAY:-}" != ":0" ] || [ "${AURI_E2E_ALLOW_DISPLAY0:-0}" = 1 ]; } || { echo "$0: refusing to use display :0" >&2; exit 97; }
# Wait for a process to end, but not forever: one that does not end is killed and reported.
await_exit() { local n=0; while kill -0 "$1" 2>/dev/null && [ "$n" -lt 150 ]; do sleep 0.1; n=$((n+1)); done
  if kill -0 "$1" 2>/dev/null; then echo "$0: process $1 did not exit within 15 seconds; killing it" >&2; kill -9 "$1"; fi; wait "$1"; }
E="$(cd "$(dirname "$0")/.." && pwd)"; AURI="${AURI_BIN:-$E/../target/release/auri}"; OUT="$E/results"; mkdir -p "$OUT"
MODE="$1"; NAME="${AURI_E2E_NAME:-keys_$MODE}"
SOCK="$("$E/harness/speechd/start.sh")" && [ -n "$SOCK" ] || { echo "$0: no private speech server" >&2; exit 97; }
auri_start() { "$AURI" run --speech-socket "$SOCK" --speech-module espeak-ng --no-autospawn --sound recording --transcript "$OUT/$NAME.transcript" --stats-file "$OUT/$NAME.stats.json" --log-level warn "$@" 2>"$OUT/$NAME.log" & AURI_PID=$!; sleep 2; }
key() { xdotool key "$1"; sleep "${2:-0.7}"; }
chord() { xdotool keydown "$1"; sleep 0.05; shift; for k in "$@"; do xdotool key "$k"; sleep 0.08; done; xdotool keyup "$MOD"; sleep 0.8; }
auri() { MOD="$1"; chord "$@"; }
caps() { xset q | grep -o 'Caps Lock: *[a-z]*' | awk '{print $3}'; }
python3 "$E/fixtures/${FIXTURE:-gtk3}_form.py" >/dev/null 2>&1 & A=$!; sleep 3
case "$MODE" in
  commands)
    auri_start
    key Tab; key Tab                  # Password, Play sound
    auri Insert Tab                   # report focus: the object, read fresh
    auri Insert Tab Tab               # twice: its name, spelled
    auri Insert t                     # window title
    auri Insert t t                   # twice: spelled
    auri Insert t t t                 # three times: copied to the clipboard
    echo "clipboard: $(python3 "$E/harness/clipboard_get.py")"
    auri Insert x                     # repeat the last announcement
    auri Insert ctrl+Up               # the synth settings ring: the rate one step up, said at once
    auri Insert ctrl+Right            # the next setting: the pitch (no voices without a speech server)
    auri Insert s                     # the next speech mode: on-demand
    key Tab                           # focus moving says nothing on demand ...
    auri Insert Tab                   # ... asking for it does
    key shift+Tab                     # back, in silence
    auri Insert s; auri Insert s; auri Insert s   # off, beeps, and talk again
    auri Insert 1                     # input help on: the keyboard is Auri's, nothing runs
    key h                             # a key with no command: its name
    auri Insert t                     # a chord: its name and what its command does, not run
    auri Insert 1                     # off again
    auri Insert o                     # no longer bound (object navigation is on the keypad)
    auri Insert KP_Begin              # the Auri Cursor: the object it is on, which is where focus is
    auri Insert n; sleep 1            # the Auri menu opens
    key Escape 1                      # and closes: focus is the application's again
    auri Insert space                 # the mode key, outside a document
    key Tab                           # the application still gets ordinary keys
    xdotool keydown Shift_L keydown Shift_R key Escape keyup Shift_R keyup Shift_L; sleep 1   # emergency chord
    auri Insert t                     # no longer a command: nothing is said
    kill -TERM $AURI_PID; await_exit $AURI_PID; echo "auri exit code after emergency chord: $?"
    NAME="${NAME}_quit"
    auri_start
    auri Insert q                     # asks what to do: Exit is chosen
    n=0; until grep -q '^say  "Exit Auri, dialog' "$OUT/$NAME.transcript" || [ "$n" -ge 200 ]; do sleep 0.1; n=$((n+1)); done
    key Return
    await_exit $AURI_PID; echo "auri exit code after quit command: $?" ;;
  capslock)
    echo "caps before: $(caps)"
    auri_start --auri-key capslock
    key Caps_Lock 0.8; echo "caps after one press while Auri runs: $(caps)"
    auri Caps_Lock t
    key Caps_Lock 0.1; key Caps_Lock 0.8; echo "caps after double press: $(caps)"
    key Caps_Lock 0.1; key Caps_Lock 0.8; echo "caps after second double press: $(caps)"
    setxkbmap us; sleep 1.5            # the user switches layout: the lock action comes back with it
    key Caps_Lock 0.8; echo "caps after one press following a layout change: $(caps)"
    echo "saved original present while running: $(ls "$XDG_RUNTIME_DIR/auri" 2>/dev/null | grep -c "keymap-.*xkb\$")"
    kill -9 $AURI_PID; wait $AURI_PID 2>/dev/null; sleep 1.2
    echo "saved original present after kill -9: $(ls "$XDG_RUNTIME_DIR/auri" 2>/dev/null | grep -c "keymap-.*xkb\$")"
    key Caps_Lock 0.3; echo "caps after one press once Auri was killed: $(caps)"; key Caps_Lock 0.3
    echo "caps at end: $(caps)" ;;
esac
kill $A 2>/dev/null
kill "$(cat "$XDG_RUNTIME_DIR/spd.bgpid")" 2>/dev/null
