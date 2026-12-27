#!/usr/bin/env bash
# Auri as the desktop's screen reader: started by systemd as Orca's unit starts
# Orca (it says it is ready and alive, reloads on SIGHUP, says it stops), by the
# session manager from an autostart entry (it registers, answers the end of the
# session and ends with it), and made MATE's screen reader by `auri desktop
# register`. What started it is not passed on to the programs it starts.
# Runs inside session.sh --wm.
set -u
[ -n "${AURI_E2E_ROOT:-}" ] || { echo "$0: not inside the isolated session (use e2e/harness/session.sh)" >&2; exit 97; }
{ [ "${DISPLAY:-}" != ":0" ] || [ "${AURI_E2E_ALLOW_DISPLAY0:-0}" = 1 ]; } || { echo "$0: refusing to use display :0" >&2; exit 97; }
E="$(cd "$(dirname "$0")/.." && pwd)"; AURI="${AURI_BIN:-$E/../target/release/auri}"; OUT="$E/results"; mkdir -p "$OUT"
R="$XDG_RUNTIME_DIR"; AURI_REAL="$(realpath "$AURI")"; : > "$OUT/desktop.log"
waitfor() { for _ in $(seq 100); do grep -q "$2" "$1" 2>/dev/null && return; sleep 0.1; done; echo "no \"$2\" in $(basename "$1")"; }
start() { "$AURI" run --speech recording --log-level info 2>>"$OUT/desktop.log" & AURI_PID=$!
  for _ in $(seq 100); do "$AURI" status >/dev/null 2>&1 && return; sleep 0.05; done; }
gone() { local n=0; while kill -0 $AURI_PID 2>/dev/null && [ $n -lt 100 ]; do sleep 0.1; n=$((n+1)); done; wait $AURI_PID; echo "auri exit code: $?"; }
inherits() { local ui; ui="$(pgrep -n -x auri-ui)"; echo "the interface inherits $1: $( [ -n "$ui" ] && tr '\0' '\n' < "/proc/$ui/environ" | grep -c "^$1=")"; }
try() { echo "\$ auri $*"; "$AURI" "$@" 2>&1 | sed "s|$AURI_REAL|AURI|g; s|$HOME|HOME|g"; echo "exit ${PIPESTATUS[0]}"; }

echo "## started by systemd"
python3 "$E/fixtures/session_manager.py" --notify "$R/notify" > "$R/notify.out" 2>&1 & N=$!
waitfor "$R/notify.out" ready
NOTIFY_SOCKET="$R/notify" WATCHDOG_USEC=300000 start
sleep 1.5
inherits NOTIFY_SOCKET
kill -HUP $AURI_PID; sleep 0.5
"$AURI" status >/dev/null 2>&1 && echo "still running after SIGHUP"
"$AURI" quit >/dev/null; gone
kill $N
echo "the watchdog was fed $( [ "$(grep -c '^WATCHDOG=1$' "$R/notify.out")" -ge 4 ] && echo 'all along' || echo 'too seldom')"
grep -v '^WATCHDOG=1$' "$R/notify.out" | sed -E 's/MONOTONIC_USEC=[0-9]+/MONOTONIC_USEC=N/'

echo "## started by the session manager"
python3 "$E/fixtures/session_manager.py" > "$R/sm.out" 2>&1 & SM=$!
waitfor "$R/sm.out" ready
sm() { gdbus call --session --dest org.gnome.SessionManager --object-path /org/gnome/SessionManager --method org.gnome.SessionManager.Emit "$1" >/dev/null; }
DESKTOP_AUTOSTART_ID=auri-test-1 start
waitfor "$R/sm.out" auri-test-1
inherits DESKTOP_AUTOSTART_ID
sm QueryEndSession; waitfor "$R/sm.out" answered
"$AURI" status >/dev/null 2>&1 && echo "still running after QueryEndSession"
sm EndSession; gone
# Ended by the user, it unregisters; not started by the session manager, it does not register.
DESKTOP_AUTOSTART_ID=auri-test-2 start
waitfor "$R/sm.out" auri-test-2
"$AURI" quit >/dev/null; gone
start; "$AURI" quit >/dev/null; gone
kill $SM
cat "$R/sm.out"

echo "## made MATE's screen reader"
export XDG_CURRENT_DESKTOP=MATE GSETTINGS_BACKEND=keyfile
show() { echo "exec $(gsettings get org.mate.applications-at-visual exec), startup $(gsettings get org.mate.applications-at-visual startup)"
  for f in "$XDG_CONFIG_HOME/autostart/auri.desktop" "$XDG_DATA_HOME/applications/auri.desktop"; do
    [ -f "$f" ] && { echo "== ${f#"$HOME"/}"; sed "s|$AURI_REAL|AURI|" "$f"; }; done; }
show
try desktop register
show
try desktop register
try desktop unregister
show
try desktop unregister
XDG_CURRENT_DESKTOP=GNOME try desktop register
