#!/usr/bin/env bash
# Fault and load scenarios. Runs inside session.sh --wm. usage: scenario_faults.sh <hung|killed|flag|storm|bus>
set -u
# Types keys and starts programs: only ever inside the isolated session.
[ -n "${AURI_E2E_ROOT:-}" ] || { echo "$0: not inside the isolated session (use e2e/harness/session.sh)" >&2; exit 97; }
{ [ "${DISPLAY:-}" != ":0" ] || [ "${AURI_E2E_ALLOW_DISPLAY0:-0}" = 1 ]; } || { echo "$0: refusing to use display :0" >&2; exit 97; }
# Wait for a process to end, but not forever: one that does not end is killed and reported.
await_exit() { local n=0; while kill -0 "$1" 2>/dev/null && [ "$n" -lt 150 ]; do sleep 0.1; n=$((n+1)); done
  if kill -0 "$1" 2>/dev/null; then echo "$0: process $1 did not exit within 15 seconds; killing it" >&2; kill -9 "$1"; fi; wait "$1"; }
E="$(cd "$(dirname "$0")/.." && pwd)"; AURI="${AURI_BIN:-$E/../target/release/auri}"; OUT="$E/results"; mkdir -p "$OUT"
MODE="$1"; NAME="fault_$MODE"
SOCK="$("$E/harness/speechd/start.sh")" && [ -n "$SOCK" ] || { echo "$0: no private speech server" >&2; exit 97; }
auri_start() { "$AURI" run --speech-socket "$SOCK" --speech-module espeak-ng --no-autospawn --sound recording --transcript "$OUT/$NAME.transcript" --stats-file "$OUT/$NAME.stats.json" --log-level "${AURI_LOG:-warn}" "$@" 2>"$OUT/$NAME.log" & AURI_PID=$!; sleep 2; }
auri_stop() { kill -TERM $AURI_PID; await_exit $AURI_PID; echo "auri exit code: $?"; }
key() { xdotool key "$1"; sleep "${2:-0.6}"; }
enabled() { busctl --user get-property org.a11y.Bus /org/a11y/bus org.a11y.Status IsEnabled | awk '{print $2}'; }
case "$MODE" in
  hung)
    python3 "$E/fixtures/gtk3_form.py" --freeze-on-banner >/dev/null 2>&1 & A=$!; sleep 3
    auri_start
    key Tab; key Tab                 # Password, Play sound
    key Tab 2.5                      # Show banner: the application freezes for 4 s; Auri must report it, not wait
    sleep 3                          # the application answers again
    key shift+Tab; key Tab
    auri_stop; kill $A ;;
  killed)
    python3 "$E/fixtures/gtk3_form.py" >/dev/null 2>&1 & A=$!; sleep 3
    auri_start
    key Tab
    kill -9 $A; sleep 1
    python3 "$E/fixtures/qt6_form.py" >/dev/null 2>&1 & B=$!; sleep 3
    key Tab; key Tab
    auri_stop; kill $B ;;
  flag)
    echo "enabled before Auri: $(enabled)"
    python3 "$E/fixtures/gtk3_form.py" >/dev/null 2>&1 & A=$!; sleep 2
    auri_start
    echo "enabled while Auri runs: $(enabled)"
    kill -9 $AURI_PID; wait $AURI_PID 2>/dev/null; sleep 0.7
    echo "enabled after Auri was killed: $(enabled)"
    auri_start
    echo "enabled after restart: $(enabled)"
    auri_stop; sleep 0.7
    echo "enabled after clean exit: $(enabled)"
    kill $A ;;
  bus)
    # The accessibility bus goes away under Auri and is started again (its
    # launcher, found by its name on this session's own bus, never by the
    # name of a program): Auri says so, connects again, and reads what is
    # started after. The registry is started by hand, as inner.sh does.
    auri_start; sleep 2
    L=$(busctl --user call org.freedesktop.DBus /org/freedesktop/DBus org.freedesktop.DBus GetConnectionUnixProcessID s org.a11y.Bus | awk '{print $2}')
    grep -qz "AURI_E2E_ROOT=$AURI_E2E_ROOT" "/proc/$L/environ" || { echo "$0: the launcher $L is not this session's" >&2; auri_stop; exit 97; }
    kill $(pgrep -P "$L") "$L"; sleep 2
    busctl --user call org.a11y.Bus /org/a11y/bus org.a11y.Bus GetAddress >/dev/null && echo "bus started again"
    /usr/lib/at-spi2-registryd >/dev/null 2>&1 & R=$!
    sleep 10
    python3 "$E/fixtures/gtk3_form.py" >/dev/null 2>&1 & A=$!; sleep 4
    auri_stop; kill $A $R ;;
  storm)
    python3 "$E/fixtures/qt6_form.py" >/dev/null 2>&1 & B=$!; sleep 2.5
    python3 "$E/fixtures/gtk3_form.py" --storm >/dev/null 2>&1 & A=$!; sleep 3
    xdotool search --name "Auri Qt6 Fixture" | head -1 | xargs -r xdotool windowactivate; sleep 1
    auri_start --subscribe-all-events
    T0=$(date +%s%N)
    for i in 1 2 3 4 5 6 7 8; do key Tab 0.5; done
    T1=$(date +%s%N)
    auri_stop
    echo "storm window seconds: $(( (T1-T0)/1000000 ))e-3"
    kill $A $B ;;
esac
kill "$(cat "$XDG_RUNTIME_DIR/spd.bgpid")" 2>/dev/null
