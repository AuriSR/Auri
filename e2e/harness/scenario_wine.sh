#!/usr/bin/env bash
# Programs written for NVDA under Wine speak through Auri: a fresh prefix,
# Auri started (recording speech, a stand-in braille display), and a Windows
# program that calls NVDA's Controller Client methods. Auri has to find the
# prefix and start its host there by itself. Then `auri wine setup` and
# `unsetup`: what they leave in the prefix. Runs inside session.sh --wm.
# Writes <name>.transcript: what the program printed, what setup left, and
# what Auri said and showed in braille.
# WINE_DESKTOP: a virtual desktop of Wine's to run the program in (name,WxH).
# usage: scenario_wine.sh <name> <program.exe>
set -u
[ -n "${AURI_E2E_ROOT:-}" ] || { echo "$0: not inside the isolated session (use e2e/harness/session.sh)" >&2; exit 97; }
NAME="$1"; PROGRAM="$2"
E="$(cd "$(dirname "$0")/.." && pwd)"; AURI="${AURI_BIN:-$E/../target/release/auri}"
OUT="$E/results"; mkdir -p "$OUT"
export WINEPREFIX="$AURI_E2E_ROOT/pfx" WINEDLLOVERRIDES="mscoree,mshtml=" WINEDEBUG=-all
wineboot --init >/dev/null 2>&1; wineserver -w
BRL_HOST="$XDG_RUNTIME_DIR/brlapi.host"
python3 "$E/harness/brlapi_display.py" "$BRL_HOST" "$OUT/$NAME.display" "$XDG_RUNTIME_DIR/brlapi.keys" & BRL=$!
n=0; while [ ! -f "$BRL_HOST" ] && [ "$n" -lt 50 ]; do sleep 0.1; n=$((n+1)); done
BRLAPI_HOST="$(cat "$BRL_HOST")" BRLAPI_AUTH=none AURI_BRAILLE= AURI_WINE= "$AURI" run --speech recording --transcript "$OUT/$NAME.transcript" \
  --log-level "${AURI_LOG:-warn}" 2>"$OUT/$NAME.log" & AURI_PID=$!
sleep "${AURI_START_DELAY:-2}"
wine ${WINE_DESKTOP:+explorer "/desktop=$WINE_DESKTOP"} "$PROGRAM" > "$OUT/$NAME.out" 2>/dev/null; RC=$?
{
  # Auri's host does not keep a prefix running: it ends with the program.
  timeout 20 wineserver -w && echo "the prefix shuts down once the program has ended"
  HOST="$WINEPREFIX/drive_c/Program Files/Auri/auri-wine-host64.exe"; COPY="$WINEPREFIX/drive_c/ProgramData/Auri/wine.json"
  "$AURI" wine setup >/dev/null 2>&1; echo "setup: exit $?"
  [ -f "$HOST" ] && echo "setup: the host is in C:\Program Files\Auri"
  [ -f "$(dirname "$HOST")/auri-wine-hook64.dll" ] && echo "setup: and the library it loads into programs to read their menus"
  [ -f "$(dirname "$HOST")/auri-wine-host32.exe" ] && [ -f "$(dirname "$HOST")/auri-wine-hook32.dll" ] && echo "setup: and the helper of 32 bits that hooks programs of 32 bits, with its library"
  CLIENTS="$WINEPREFIX/drive_c/windows/system32/nvdaControllerClient.dll $WINEPREFIX/drive_c/windows/system32/nvdaControllerClient64.dll $WINEPREFIX/drive_c/windows/syswow64/nvdaControllerClient.dll $WINEPREFIX/drive_c/windows/syswow64/nvdaControllerClient32.dll"
  n=0; for c in $CLIENTS; do [ -f "$c" ] && n=$((n+1)); done
  [ "$n" = 4 ] && echo "setup: NVDA's client library, Auri's, in the system's directories of 64 and 32 bits"
  timeout 20 wineserver -w && echo "setup: the prefix shuts down"
  grep -q '"AuriWineHost"=' "$WINEPREFIX/system.reg" && echo "setup: Wine starts the host with the prefix"
  [ "$(stat -c %a "$COPY" 2>/dev/null)" = 600 ] && echo "setup: the bridge's file copied into the prefix, for the user alone"
  "$AURI" wine list --json | grep -q '"launcher":"Wine","bits":64,"set_up":true,"client":true' && echo "list: the prefix, set up"
  "$AURI" wine setup --no-client >/dev/null 2>&1; echo "setup without the client library: exit $?"
  n=0; for c in $CLIENTS; do [ -e "$c" ] && n=$((n+1)); done
  [ -f "$HOST" ] && [ "$n" = 0 ] && echo "setup without the client library: the host alone is there"
  "$AURI" wine list --json | grep -q '"set_up":true,"client":false' && echo "list: the prefix, without the library"
  timeout 20 wineserver -w
  "$AURI" wine unsetup >/dev/null 2>&1; echo "unsetup: exit $?"
  timeout 20 wineserver -w && echo "unsetup: the prefix shuts down"
  n=0; for c in $CLIENTS; do [ -e "$c" ] && n=$((n+1)); done
  [ ! -e "$HOST" ] && [ ! -e "$COPY" ] && [ "$n" = 0 ] && ! grep -q '"AuriWineHost"=' "$WINEPREFIX/system.reg" && echo "unsetup: nothing of Auri's is left in the prefix"
} >> "$OUT/$NAME.out"
kill -TERM $AURI_PID; wait $AURI_PID
wineserver -k 2>/dev/null; kill $BRL 2>/dev/null
{ cat "$OUT/$NAME.out"; grep -E '^(say|brl) ' "$OUT/$NAME.transcript"; } > "$OUT/$NAME.kept"; mv "$OUT/$NAME.kept" "$OUT/$NAME.transcript"
exit $RC
