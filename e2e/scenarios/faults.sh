# Applications that die, hang or flood, the accessibility bus lost, Auri itself killed.

fault() { session e2e/harness/scenario_faults.sh "$1" > "e2e/results/fault_$1.out"; }

fault_killed() {
  fault killed; golden fault_killed
  check "Auri goes on and ends as it should" grep -q "auri exit code: 0" e2e/results/fault_killed.out
}
add fault_killed fault_killed

fault_hung() {
  fault hung
  check "an application that hangs is said not to respond" grep -q 'is not responding' e2e/results/fault_hung.transcript
  # What the focus reads is asked for together, a few dozen calls that miss the same deadline:
  # up to 64 are one or two deadlines, many more are calls that each waited for their own.
  check "it cost a deadline or two ($(stat fault_hung "j['call_timeouts']") calls)" [ "$(stat fault_hung "1<=j['call_timeouts']<=64")" = True ]
}
add fault_hung fault_hung

fault_flag() {
  fault flag
  local seen; seen="$(grep '^enabled' e2e/results/fault_flag.out | awk '{print $NF}' | tr '\n' ' ')"
  check "the bus's flag follows Auri: off, on, off after kill -9, on again, off as it ends (saw: $seen)" [ "$seen" = "false true false true false " ]
}
add fault_flag fault_flag

fault_bus() { fault bus; said fault_bus; }
add fault_bus fault_bus

# Half a million signals while the focus moves. The first announcement waits for the greeting
# (what the focus says does not cut it off), so the ones after it are measured.
fault_storm() {
  fault storm; golden fault_storm
  check "the signals did not reach the core's queue ($(stat fault_storm "j['signals']"))" [ "$(stat fault_storm "j['signals']>=500000 and j['events_shed']==0")" = True ]
  local p95; p95=$(stat fault_storm "(lambda s: round(s[max(0, round((len(s) - 1) * 0.95))], 3) if s else 999)(sorted(j['event_to_speech_request_samples_ms'][1:]))")
  check "the focus is said within 50 ms at the 95th percentile ($p95 ms)" python3 -c "import sys; sys.exit(not $p95 < 50)"
}
add_alone fault_storm fault_storm

# A new Auri takes the place of the one that runs, and kills one that hangs after four seconds.
cli() { session "e2e/harness/$2" "${@:3}" > "e2e/results/$1.transcript"; golden "$1"; }
add replace_running cli replace_running replace_running.sh
