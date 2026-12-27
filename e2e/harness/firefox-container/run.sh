#!/usr/bin/env bash
# Run an Auri end-to-end scenario against Firefox inside the container (Firefox is
# not required on the host). The image has no speech server, so the silent
# recording backend is used: this validates accessibility, not audio.
# usage: run.sh <name> <tabs> <backtabs> [env assignments...]
R="$(cd "$(dirname "$0")/../../.." && pwd)"; NAME="$1"; TABS="$2"; BACK="$3"; shift 3
ENVS=(); for kv in "$@"; do ENVS+=(-e "$kv"); done
exec docker run --rm --shm-size=2g --cpus=3 --cpu-shares=128 -v "$R:/work:ro" -v "$R/e2e/results:/work/e2e/results" \
  -e AURI_E2E_ALLOW_DISPLAY0=1 -e AURI_SPEECH=recording -e APP_START_DELAY=14 -e AURI_BIN=/work/target/release/auri "${ENVS[@]}" "${AURI_E2E_IMAGE:-auri-firefox}" \
  /work/e2e/harness/session.sh --wm -- /work/e2e/harness/scenario_tab.sh "$NAME" "$TABS" "$BACK" -- /work/e2e/harness/firefox.sh "file:///work/e2e/fixtures/pages/form.html"
