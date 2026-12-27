#!/usr/bin/env bash
# One end-to-end scenario: start an application, start Auri against the private
# silent speech server, navigate with Tab and Shift+Tab, stop Auri, print the
# transcript. Runs inside session.sh --wm.
# usage: scenario_tab.sh <name> <tabs> <backtabs> -- <application command...>
set -u
# Types keys and starts programs: only ever inside the isolated session.
[ -n "${AURI_E2E_ROOT:-}" ] || { echo "$0: not inside the isolated session (use e2e/harness/session.sh)" >&2; exit 97; }
{ [ "${DISPLAY:-}" != ":0" ] || [ "${AURI_E2E_ALLOW_DISPLAY0:-0}" = 1 ]; } || { echo "$0: refusing to use display :0" >&2; exit 97; }
# Wait for a process to end, but not forever: one that does not end is killed and reported.
await_exit() { local n=0; while kill -0 "$1" 2>/dev/null && [ "$n" -lt 150 ]; do sleep 0.1; n=$((n+1)); done
  if kill -0 "$1" 2>/dev/null; then echo "$0: process $1 did not exit within 15 seconds; killing it" >&2; kill -9 "$1"; fi; wait "$1"; }
NAME="$1"; TABS="$2"; BACK="$3"; shift 4
E="$(cd "$(dirname "$0")/.." && pwd)"; AURI="${AURI_BIN:-$E/../target/release/auri}"
OUT="$E/results"; mkdir -p "$OUT"
# AURI_SPEECH=recording uses the silent recording backend instead of the private speech server.
# Auri's sounds are recorded in the transcript and never played, either way.
if [ "${AURI_SPEECH:-speechd}" = recording ]; then SPEECH_ARGS=(--speech recording)
else SOCK="$("$E/harness/speechd/start.sh")" && [ -n "$SOCK" ] || { echo "$0: no private speech server" >&2; exit 97; }; SPEECH_ARGS=(--speech-socket "$SOCK" --speech-module espeak-ng --no-autospawn --sound recording); fi
start_app() { "$@" >"$XDG_RUNTIME_DIR/app.log" 2>&1 & APP=$!; sleep "${APP_START_DELAY:-3}"; }
# AURI_FIRST=1 starts Auri before the application (required for Chromium-family applications).
[ "${AURI_FIRST:-0}" = 1 ] || start_app "$@"
"$AURI" run "${SPEECH_ARGS[@]}" --transcript "$OUT/$NAME.transcript" --stats-file "$OUT/$NAME.stats.json" \
        --log-level "${AURI_LOG:-warn}" ${AURI_CONFIG:+--config "$AURI_CONFIG"} ${AURI_ARGS:-} 2>"$OUT/$NAME.log" & AURI_PID=$!
sleep "${AURI_START_DELAY:-2}"
[ "${AURI_FIRST:-0}" = 1 ] && start_app "$@"
[ -n "${PRE_KEYS:-}" ] && { eval "$PRE_KEYS"; sleep 0.6; }
for i in $(seq "$TABS"); do xdotool key Tab; sleep "${KEY_DELAY:-0.6}"; done
for i in $(seq "$BACK"); do xdotool key shift+Tab; sleep "${KEY_DELAY:-0.6}"; done
sleep "${SETTLE:-0}"
kill -TERM $AURI_PID; await_exit $AURI_PID; RC=$?
kill $APP 2>/dev/null; pkill -f "$HOME/browser-profile" 2>/dev/null
pkill -f "$HOME/ffprofile" 2>/dev/null
[ -f "$XDG_RUNTIME_DIR/spd.bgpid" ] && kill "$(cat "$XDG_RUNTIME_DIR/spd.bgpid")" 2>/dev/null
echo "auri exit code: $RC"
exit $RC
