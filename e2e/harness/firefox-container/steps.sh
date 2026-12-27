#!/usr/bin/env bash
# Run a steps scenario against Firefox inside the container (see run.sh beside this file).
# usage: steps.sh <name> <steps file, relative to the repository> <page, relative to e2e/fixtures/pages> [env assignments...]
R="$(cd "$(dirname "$0")/../../.." && pwd)"; NAME="$1"; STEPS="$2"; PAGE="$3"; shift 3
ENVS=(); for kv in "$@"; do ENVS+=(-e "$kv"); done
exec docker run --rm --shm-size=2g --cpus=3 --cpu-shares=128 -v "$R:/work:ro" -v "$R/e2e/results:/work/e2e/results" \
  -e AURI_E2E_ALLOW_DISPLAY0=1 -e AURI_SPEECH=recording -e APP_START_DELAY=14 -e AURI_FIRST=1 -e AURI_BIN=/work/target/release/auri "${ENVS[@]}" "${AURI_E2E_IMAGE:-auri-firefox}" \
  /work/e2e/harness/session.sh --wm -- /work/e2e/harness/scenario_steps.sh "$NAME" "/work/$STEPS" -- /work/e2e/harness/firefox.sh "file:///work/e2e/fixtures/pages/$PAGE"
