#!/usr/bin/env bash
# A new Auri takes the place of the one running, as a new NVDA does: the one
# running is asked to end, and one that hangs (stopped here) is killed after
# four seconds. One that could not read leaves the one running alone. Prints what happened to each. Runs inside session.sh.
set -u
[ -n "${AURI_E2E_ROOT:-}" ] || { echo "$0: not inside the isolated session" >&2; exit 97; }
E="$(cd "$(dirname "$0")/.." && pwd)"; AURI="${AURI_BIN:-$E/../target/release/auri}"; OUT="$E/results"
rm -f "$OUT"/replace_first.* "$OUT"/replace_deaf.* "$OUT"/replace_second.* "$OUT"/replace_third.*
start() { "$AURI" run --speech recording --no-interface --transcript "$OUT/replace_$1.transcript" 2>"$OUT/replace_$1.log" & }
ready() { local n=0; until grep -q '^say  "Auri ready"' "$OUT/replace_$1.transcript" 2>/dev/null || [ "$n" -ge 100 ]; do sleep 0.1; n=$((n+1)); done
  grep -q '^say  "Auri ready"' "$OUT/replace_$1.transcript" 2>/dev/null && echo "$1 ready" || echo "$1 not ready"; }
# Waits are bounded: one that does not end is killed, reported, and the check goes on.
ended() { local n=0; while kill -0 "$1" 2>/dev/null && [ "$n" -lt "$2" ]; do sleep 0.1; n=$((n+1)); done
  if kill -0 "$1" 2>/dev/null; then echo "$3 did not end within $(($2 / 10)) s"; kill -9 "$1" 2>/dev/null; fi; wait "$1"; }
trap 'kill -9 $(jobs -p) 2>/dev/null' EXIT
start first; FIRST=$!; ready first
# One that cannot read is of no use to anyone: without the accessibility bus, or come later than it was to restart Auri.
AT_SPI_BUS_ADDRESS="unix:path=$AURI_E2E_ROOT/no-bus" start deaf; DEAF=$!; ended "$DEAF" 100 deaf; echo "one without the accessibility bus ended with $?"
AURI_TAKES_PLACE_BEFORE=1 start deaf; DEAF=$!; ended "$DEAF" 100 late; echo "one that comes too late ended with $?"
if kill -0 "$FIRST" 2>/dev/null; then echo "first still runs"; else echo "first is gone"; start first; FIRST=$!; ready first; fi
start second; SECOND=$!; ended "$FIRST" 100 first; echo "first ended with $?"; ready second
grep -q '^say  "Auri exiting"' "$OUT/replace_first.transcript" && echo "first said it was exiting"
# The second hangs: the third waits four seconds for it, then kills it.
kill -STOP "$SECOND"; at=$(date +%s.%N)
start third; THIRD=$!; ended "$SECOND" 150 second; code=$?; took=$(echo "$(date +%s.%N) - $at" | bc)
echo "second (hung) ended with $code, after at least 4 s: $(echo "$took >= 4" | bc)"; ready third
kill -TERM "$THIRD"; ended "$THIRD" 100 third; echo "third ended with $?"
