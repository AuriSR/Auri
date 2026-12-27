#!/usr/bin/env bash
# Launch a Chromium-family browser inside the isolated session with a throwaway profile.
# usage: browser.sh <chromium|brave> [--hide-procs] <url>
# --hide-procs runs it in its own PID namespace so it cannot see processes of the
# host session (in particular the user's real screen reader) through /proc.
BIN="$1"; shift
HIDE=0; [ "${1:-}" = "--hide-procs" ] && { HIDE=1; shift; }
URL="$1"
[ -n "${AURI_E2E_ROOT:-}" ] || { echo "not isolated" >&2; exit 97; }
ARGS=(--user-data-dir="$HOME/browser-profile" --no-first-run --no-default-browser-check --disable-gpu
      --password-store=basic --disable-features=Translate --window-size=1100,900 "$URL")
# In the Wayland test session there is no X server to fall back on.
[ "${XDG_SESSION_TYPE:-}" = wayland ] && ARGS=(--ozone-platform=wayland "${ARGS[@]}")
if [ "$HIDE" = 1 ]; then
  exec unshare --user --map-user="$(id -u)" --map-group="$(id -g)" --pid --fork --mount-proc "$BIN" "${ARGS[@]}"
else
  exec "$BIN" "${ARGS[@]}"
fi
