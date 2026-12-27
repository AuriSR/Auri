#!/usr/bin/env bash
# A Windows program under Wine read as NVDA reads Windows' own controls: a
# fresh prefix, Auri started first (it finds the prefix and starts its host
# there by itself), then the program and the keys of a steps file, as
# scenario_steps.sh presses them. Runs inside session.sh --wm.
# usage: scenario_wine_access.sh <name> <steps file> <program.exe> [its arguments]
# WINE_WRAP: what runs Wine (a container: bwrap with namespaces of its own).
# WINE_DESKTOP: a virtual desktop of Wine's to run the program in (name,WxH).
# WINE_GECKO: wine-gecko's installers (paths without spaces, apart by spaces: of
# 64 bits, and of 32 for programs of 32), put in the prefix as Wine puts them,
# for MSHTML's pages (MSHTML is otherwise switched off, which saves its asking).
# WINE_FRESH: the prefix is left for the program to make, as a user's first program makes it: Wine asks
# whether to fetch Mono and Gecko meanwhile (nothing is fetched unless a key says so).
set -u
[ -n "${AURI_E2E_ROOT:-}" ] || { echo "$0: not inside the isolated session (use e2e/harness/session.sh)" >&2; exit 97; }
NAME="$1"; STEPS="$2"; PROGRAM="$3"; shift 3
E="$(cd "$(dirname "$0")/.." && pwd)"
export WINEPREFIX="$AURI_E2E_ROOT/pfx" WINEDLLOVERRIDES="mscoree,mshtml=" WINEDEBUG=-all AURI_WINE=
if [ -n "${WINE_GECKO:-}" ]; then
  # shellcheck disable=SC2086 # several installers, apart by spaces
  mkdir -p "$HOME/.cache/wine" && cp $WINE_GECKO "$HOME/.cache/wine/" && export WINEDLLOVERRIDES="mscoree="
fi
if [ -n "${WINE_FRESH:-}" ]; then unset WINEDLLOVERRIDES; else wineboot --init >/dev/null 2>&1; wineserver -w; fi
AURI_FIRST=1 AURI_SPEECH=recording APP_START_DELAY="${APP_START_DELAY:-6}" KEY_DELAY="${KEY_DELAY:-0.8}" \
  "$E/harness/scenario_steps.sh" "$NAME" "$STEPS" -- ${WINE_WRAP:-} wine ${WINE_DESKTOP:+explorer "/desktop=$WINE_DESKTOP"} "$PROGRAM" "$@"; RC=$?
wineserver -k 2>/dev/null
exit $RC
