#!/usr/bin/env bash
# Auri Agent, asked through its chat, with a stand-in for the model provider
# (e2e/fixtures/agent_model.py) on a local port: nothing leaves the computer,
# and no key is read from or written to a keyring. Runs inside session.sh --wm.
# usage: scenario_agent.sh <name> <steps file> -- <application command...>
set -u
[ -n "${AURI_E2E_ROOT:-}" ] || { echo "$0: not inside the isolated session (use e2e/harness/session.sh)" >&2; exit 97; }
E="$(cd "$(dirname "$0")/.." && pwd)"; NAME="$1"
PORT_FILE="$XDG_RUNTIME_DIR/agent-model.port"; rm -f "$PORT_FILE"
python3 "$E/fixtures/agent_model.py" "$PORT_FILE" & MODEL=$!
trap 'kill $MODEL 2>/dev/null' EXIT
n=0; while [ ! -s "$PORT_FILE" ] && [ "$n" -lt 50 ]; do sleep 0.1; n=$((n+1)); done
[ -s "$PORT_FILE" ] || { echo "$0: the stand-in model did not start" >&2; exit 97; }
mkdir -p "$E/results/$NAME.d"
printf '[agent]\nenabled = true\nprovider = "ollama"\nollama_model = "stand-in"\nollama_address = "http://127.0.0.1:%s"\n%s\n' \
  "$(cat "$PORT_FILE")" "${AGENT_CONFIG:-}" > "$E/results/$NAME.d/config.toml"
export AURI_CONFIG="$E/results/$NAME.d/config.toml" AURI_AGENT_KEYRING=off
"$E/harness/scenario_steps.sh" "$@"
