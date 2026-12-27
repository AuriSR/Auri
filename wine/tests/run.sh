#!/usr/bin/env bash
# Tests of what the host and the hook library do with what a program
# answers: built with MinGW-w64 as wine/build.sh builds them, and run under
# Wine in a fresh prefix inside a test session of its own (e2e/harness:
# its own display, home and runtime directory), never the user's.
# usage: wine/tests/run.sh [output directory]
set -eu -o pipefail
T="$(cd "$(dirname "$0")" && pwd)"; W="$T/.."; R="$W/.."
OUT="${1:-$R/target/wine-tests}"
if [ -z "${AURI_E2E_ROOT:-}" ]; then
  mkdir -p "$OUT"
  WINE_IDL="${WINE_IDL:-/usr/include/wine}"
  widl --win64 -h -o "$OUT/ia2.h" -I"$WINE_IDL/windows" "$WINE_IDL/iaccessible2.idl"
  widl --win64 -u -o "$OUT/ia2_i.c" -I"$WINE_IDL/windows" "$WINE_IDL/iaccessible2.idl"
  cc="x86_64-w64-mingw32-gcc -O2 -Wall -Wextra -Wno-missing-field-initializers -municode -I$OUT -I$W"
  $cc -o "$OUT/list_text.exe" "$T/list_text.c" "$W/access_list.c" -luser32
  # The method tables made up there are of 64 bits only.
  $cc -o "$OUT/html_copy.exe" "$T/html_copy.c" "$W/doc_walk_html.c" "$W/doc_html_read.c" "$W/doc_html_labels.c" "$W/doc_walk.c" \
    "$W/access_ia2.c" "$W/ia2_said.c" "$W/access_msaa_kinds.c" "$OUT/ia2_i.c" -luser32 -loleacc -lole32 -loleaut32 -luuid
  exec "$R/e2e/harness/session.sh" --no-a11y -- "$0" "$OUT"
fi
export WINEPREFIX="$AURI_E2E_ROOT/pfx" WINEDLLOVERRIDES="mscoree,mshtml=,winepulse.drv,winealsa.drv=" WINEDEBUG=-all
wineboot --init >/dev/null 2>&1; wineserver -w
failed=0
for t in list_text html_copy; do
  timeout 120 wine "$OUT/$t.exe" 2>/dev/null | tr -d '\r' || failed=1
done
wineserver -k 2>/dev/null || true
exit $failed
