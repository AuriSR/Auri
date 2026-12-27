#!/usr/bin/env bash
# One end-to-end scenario in the Wayland test session, driven by a steps
# file as the X11 scenarios are (e2e/harness/scenario_steps.sh): start an
# application, start Auri, type the keys of each step, stop Auri. The keys
# are typed on the bench of the test helper, so each goes the whole way a
# key goes in a Wayland session: helper, Auri's verdict, and, when it is
# not Auri's, the compositor and the application.
# usage: scenario_steps.sh <name> <steps file> -- <application command...>
# A steps file has one step per line: "what the step does|key key key".
set -u
[ -n "${AURI_E2E_ROOT:-}" ] && [ -n "${AURI_E2E_BENCH:-}" ] || { echo "$0: not inside the isolated Wayland session (use e2e/harness/wayland/session.sh)" >&2; exit 97; }
await_exit() { local n=0; while kill -0 "$1" 2>/dev/null && [ "$n" -lt 150 ]; do sleep 0.1; n=$((n+1)); done
  if kill -0 "$1" 2>/dev/null; then echo "$0: process $1 did not exit within 15 seconds; killing it" >&2; kill -9 "$1"; fi; wait "$1"; }
NAME="$1"; STEPS="$2"; shift 3
H="$(cd "$(dirname "$0")" && pwd)"; E="$(cd "$H/../.." && pwd)"; AURI="${AURI_BIN:-$E/../target/release/auri}"
OUT="$E/results"; mkdir -p "$OUT"
start_app() { "$@" >"$XDG_RUNTIME_DIR/app.log" 2>&1 & APP=$!; sleep "${APP_START_DELAY:-3}"; }
# AURI_FIRST=1 starts Auri before the application (required for Chromium-family applications).
[ "${AURI_FIRST:-0}" = 1 ] || start_app "$@"
"$AURI" run --speech recording --transcript "$OUT/$NAME.transcript" --stats-file "$OUT/$NAME.stats.json" \
        --log-level "${AURI_LOG:-warn}" ${AURI_CONFIG:+--config "$AURI_CONFIG"} ${AURI_ARGS:-} 2>"$OUT/$NAME.log" & AURI_PID=$!
sleep "${AURI_START_DELAY:-2}"
[ "${AURI_FIRST:-0}" = 1 ] && start_app "$@"
while IFS='|' read -r label keys; do
  case "$label" in ''|'#'*) continue;; esac
  for k in $keys; do python3 "$H/type_keys.py" "$AURI_E2E_BENCH" "$k"; sleep "${KEY_DELAY:-0.6}"; done
done < "$STEPS"
sleep "${SETTLE:-0}"
kill -TERM $AURI_PID; await_exit $AURI_PID; RC=$?
kill $APP 2>/dev/null; pkill -f "$HOME/browser-profile" 2>/dev/null
echo "auri exit code: $RC"
exit $RC
