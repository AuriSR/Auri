#!/usr/bin/env bash
# Type into what has the focus faster than an application reports it: keys that
# go down before the ones before them come up, and texts at full speed.
# Runs inside the isolated session (scenario_steps.sh, PRE_KEYS).
[ -n "${AURI_E2E_ROOT:-}" ] || { echo "not isolated" >&2; exit 97; }
chord() { local all=() k; for k in "$@"; do all+=(keydown "$k"); done; for k in "$@"; do all+=(keyup "$k"); done; xdotool "${all[@]}"; }
for _ in $(seq "${TAB_TO:-0}"); do xdotool key Tab; sleep 0.5; done
sleep 0.5
for _ in 1 2 3; do chord a s; sleep 0.25; chord d f g; sleep 0.25; done; sleep 1.2
xdotool type --delay 0 "hello quick typing here"; sleep 1.2
xdotool type --delay 4 "another line of words"; sleep 1.2
xdotool type --delay 15 "slower words again"; sleep 1.2
for _ in 1 2 3; do chord t h e space; sleep 0.15; chord space i t; sleep 0.15; done; sleep 1.2
# A line longer than a terminal is wide.
[ "${THEN_ENTER:-0}" = 1 ] && for delay in 0 6; do xdotool type --delay "$delay" "a line of words that goes on and on, past the edge of the terminal, a bit at a time - "; sleep 1.2; done
# A word the shell is given with Enter right after its last character.
if [ "${THEN_ENTER:-0}" = 1 ]; then xdotool key Control+u; sleep 0.5; xdotool type --delay 0 "echo done"; xdotool key Return; sleep 1.2; fi
