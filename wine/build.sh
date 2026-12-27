#!/usr/bin/env bash
# Builds Auri's programs for Wine with MinGW-w64 and widl, into target/wine:
#   target/wine/auri-wine-host64.exe, target/wine/auri-wine-host32.exe, and the
#   library each has Wine load into programs: auri-wine-hook64.dll, auri-wine-hook32.dll; and Auri's client
#   library for programs written for NVDA that bring none: nvdaControllerClient64.dll, nvdaControllerClient32.dll
# usage: wine/build.sh [output directory]
set -eu
W="$(cd "$(dirname "$0")" && pwd)"
OUT="${1:-$W/../target/wine}"
# Wine's IDL files (iaccessible2.idl), where its development files put them.
WINE_IDL="${WINE_IDL:-/usr/include/wine}"
[ -f "$WINE_IDL/iaccessible2.idl" ] || { echo "$0: $WINE_IDL/iaccessible2.idl is missing (Wine's development files; or set WINE_IDL)" >&2; exit 2; }
mkdir -p "$OUT"
for bits in 64 32; do
  case $bits in 64) cc=x86_64-w64-mingw32-gcc;; 32) cc=i686-w64-mingw32-gcc;; esac
  command -v "$cc" >/dev/null || { echo "$0: $cc is not installed" >&2; exit 2; }
  G="$OUT/gen$bits"; mkdir -p "$G"
  # One output a run: given both, widl writes only the header.
  widl --win$bits -h -o "$G/nvda_controller.h" --prefix-server=auri_ "$W/nvda_controller.idl"
  widl --win$bits -s -o "$G/nvda_controller_s.c" --prefix-server=auri_ "$W/nvda_controller.idl"
  mkdir -p "$G/client"
  widl --win$bits -h -o "$G/client/nvda_controller.h" --prefix-client=rpc_ "$W/nvda_controller.idl"
  widl --win$bits -c -o "$G/client/nvda_controller_c.c" --prefix-client=rpc_ "$W/nvda_controller.idl"
  # IAccessible2, as Wine has it (its ia2comproxy marshals it between programs).
  widl --win$bits -h -o "$G/ia2.h" -I"$WINE_IDL/windows" "$WINE_IDL/iaccessible2.idl"
  widl --win$bits -u -o "$G/ia2_i.c" -I"$WINE_IDL/windows" "$WINE_IDL/iaccessible2.idl"
  # What widl generates leaves fields to their defaults.
  "$cc" -O2 -Wall -Wextra -Wno-missing-field-initializers -municode -mwindows -static -I"$G" -I"$W" -o "$OUT/auri-wine-host$bits.exe" \
    "$W/host.c" "$W/host_desktops.c" "$W/host_marks.c" "$W/link.c" "$W/access.c" "$W/access_out.c" "$W/access_read.c" "$W/access_tree.c" "$W/access_kinds.c" "$W/access_list.c" "$W/access_front.c" "$W/access_act.c" "$W/access_answer.c" "$W/access_format.c" "$W/access_msaa.c" "$W/access_msaa_walk.c" "$W/access_msaa_kinds.c" "$W/access_uia.c" "$W/access_uia_read.c" "$W/access_uia_events.c" "$W/access_uia_ask.c" "$W/access_ia2.c" "$W/access_ia2_text.c" "$W/access_ia2_events.c" "$W/ia2_said.c" "$W/access_document.c" "$W/doc_walk.c" "$W/access_text.c" "$W/access_remote.c" "$W/access_poll.c" "$W/access_menu.c" "$W/access_hooks.c" \
    "$G/nvda_controller_s.c" "$G/ia2_i.c" -lrpcrt4 -lws2_32 -luser32 -lbcrypt -loleacc -luiautomationcore -lole32 -loleaut32 -luuid
  # Exported by its name alone, as the host asks for it (not auri_menu_hook@12 of 32 bits).
  "$cc" -O2 -Wall -Wextra -shared -static -Wl,--kill-at -I"$G" -I"$W" -o "$OUT/auri-wine-hook$bits.dll" "$W/hook.c" "$W/hook_document.c" "$W/hook_uia.c" "$W/hook_note.c" "$W/hook_text.c" "$W/hook_html.c" "$W/doc_walk_html.c" "$W/doc_html_read.c" "$W/doc_html_labels.c" \
    "$W/doc_walk.c" "$W/access_ia2.c" "$W/ia2_said.c" "$W/hook_ia2.c" "$W/hook_teller.c" "$W/hook_patch.c" "$W/access_msaa_kinds.c" "$G/ia2_i.c" -luser32 -loleacc -lole32 -loleaut32 -luuid
  # NVDA's names, undecorated in 32 bits as NVDA's own library has them.
  "$cc" -O2 -Wall -Wextra -Wno-missing-field-initializers -shared -static -Wl,--enable-stdcall-fixup -I"$G/client" -I"$W" \
    -o "$OUT/nvdaControllerClient$bits.dll" "$W/client.c" "$G/client/nvda_controller_c.c" "$W/client.def" -lrpcrt4 -luser32
done
echo "$OUT"
