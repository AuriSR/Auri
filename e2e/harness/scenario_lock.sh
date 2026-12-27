#!/usr/bin/env bash
# A lock screen: a stand-in for MATE's screen saver (e2e/fixtures/lock_saver.py)
# locks the session over the form; only its unlock dialog is read and only
# NVDA's safe commands run, and once it is unlocked the form's focus is said
# again. Runs inside session.sh --wm.
set -u
# Types keys and starts programs: only ever inside the isolated session.
[ -n "${AURI_E2E_ROOT:-}" ] || { echo "$0: not inside the isolated session (use e2e/harness/session.sh)" >&2; exit 97; }
{ [ "${DISPLAY:-}" != ":0" ] || [ "${AURI_E2E_ALLOW_DISPLAY0:-0}" = 1 ]; } || { echo "$0: refusing to use display :0" >&2; exit 97; }
E="$(cd "$(dirname "$0")/.." && pwd)"; AURI="${AURI_BIN:-$E/../target/release/auri}"; OUT="$E/results"; mkdir -p "$OUT"
NAME=lock_screen
python3 "$E/fixtures/gtk3_form.py" >/dev/null 2>&1 & FORM=$!; sleep 3
"$AURI" run --speech recording --automation control --transcript "$OUT/$NAME.transcript" --log-level debug 2>"$OUT/$NAME.log" & AURI_PID=$!
for i in $(seq 100); do "$AURI" status >/dev/null 2>&1 && break; sleep 0.05; done
# What a command says; sequence numbers are left out of the comparison.
try() { echo "\$ auri $*"; "$AURI" "$@" 2>&1 | sed -E 's/^[0-9]+: /: /'; }
saver() { echo "\$ saver $1"; gdbus call --session --dest org.mate.ScreenSaver --object-path /org/mate/ScreenSaver --method "org.mate.ScreenSaver.$1" "${@:2}" >/dev/null; }
settle() { sleep "${1:-2}"; "$AURI" wait settled >/dev/null; }
"$AURI" wait settled --timeout 10s >/dev/null
try command run read.focus
python3 "$E/fixtures/lock_saver.py" > "$XDG_RUNTIME_DIR/saver.out" 2>&1 & SAVER=$!
for i in $(seq 50); do grep -q ready "$XDG_RUNTIME_DIR/saver.out" 2>/dev/null && break; sleep 0.1; done
LAST="$("$AURI" status --json | sed -E 's/.*"last_output":([0-9]+).*/\1/')"
saver Lock; settle 3
echo "said as it locked:"; "$AURI" output --since "$LAST" 2>&1 | sed -E 's/^[0-9]+: /: /'
try command run read.focus
try command run read.window-title
# Not safe on a lock screen: these say nothing.
try command run read.clipboard
try command run speech.repeat-last
try command run read.foreground
# The Auri Cursor goes no further than what draws the lock screen.
try command run object.parent
try command run object.parent
try command run object.parent
try command run object.next
try command run object.previous
LAST="$("$AURI" status --json | sed -E 's/.*"last_output":([0-9]+).*/\1/')"
saver SetActive false; settle 3
echo "said as it unlocked:"; "$AURI" output --since "$LAST" 2>&1 | sed -E 's/^[0-9]+: /: /'
try command run read.foreground
"$AURI" quit >/dev/null 2>&1; wait $AURI_PID; echo "auri exit code: $?"
kill $SAVER $FORM 2>/dev/null
