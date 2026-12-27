# Windows programs under Wine, each in a new prefix: Auri finds it, starts its host there and
# reads what NVDA reads. Most run twice, as programs of 64 bits and of 32, whose memory is laid out
# otherwise and which another part of the host reads.

W=e2e/results/wine_programs
compile() { # bits program sources...
  local mingw=x86_64-w64-mingw32; [ "$1" = 32 ] && mingw=i686-w64-mingw32
  "$mingw-gcc" -O2 -municode -o "$W/$2.exe" "${@:3}"
}
resource() { local mingw=x86_64-w64-mingw32; [ "$1" = 32 ] && mingw=i686-w64-mingw32; "$mingw-windres" "e2e/fixtures/$2.rc" -O coff -o "$W/$2$1.res"; }
# Auri's host, and the programs of the scenarios with client stubs that widl makes of Auri's IDL.
wine_build() (
  set -e; set -x; mkdir -p "$W"; F=e2e/fixtures; GUI=-mwindows; MSAA="-loleacc -lole32 -loleaut32 -luuid"; UIA="-luiautomationcore -lole32 -loleaut32 -luuid"
  wine/build.sh
  widl --win64 -h -o "$W/nvda_controller.h" --prefix-client=rpc_ wine/nvda_controller.idl
  widl --win64 -c -o "$W/nvda_controller_c.c" --prefix-client=rpc_ wine/nvda_controller.idl
  compile 64 wine_controller -static -I"$W" $F/wine_controller.c "$W/nvda_controller_c.c" -lrpcrt4
  compile 64 wine_form $GUI $F/wine_form.c
  resource 64 wine_prompt; compile 64 wine_prompt $GUI $F/wine_prompt.c "$W/wine_prompt64.res" -lcomctl32
  for bits in 64 32; do
    end=""; [ $bits = 32 ] && end=32
    compile $bits "wine_client$end" -static $F/wine_client.c
    compile $bits "wine_menu$end" $GUI $F/wine_menu.c
    compile $bits "wine_controls$end" $GUI $F/wine_controls.c -lcomctl32
    resource $bits wine_dialog; compile $bits "wine_dialog$end" $GUI $F/wine_dialog.c "$W/wine_dialog$bits.res" -lcomctl32
    compile $bits "wine_kinds$end" $GUI $F/wine_kinds.c -lcomctl32
    compile $bits "wine_msaa$end" $GUI $F/wine_msaa.c $MSAA
    compile $bits "wine_ia2$end" $GUI -Itarget/wine/gen$bits $F/wine_ia2.c $F/wine_ia2_acc.c $F/wine_ia2_text.c target/wine/gen$bits/ia2_i.c $MSAA
    compile $bits "wine_uia$end" $GUI $F/wine_uia.c $F/wine_uia_text.c $UIA
  done
)
wine_ready() { needs wine widl x86_64-w64-mingw32-gcc i686-w64-mingw32-gcc || return; once wine_programs wine_build || { bad "$CURRENT: the Wine host or a program does not build (e2e/results/wine_programs.build)"; return 1; }; }

# What a program asks of NVDA through NVDA's interfaces is said and shown in braille.
wine_client() { wine_ready || return; session e2e/harness/scenario_wine.sh "$CURRENT" "$R/$W/$1.exe" > /dev/null; }
# What a program shows is read: steps program [arguments...]
wine_reads() {
  wine_ready || return
  session e2e/harness/scenario_wine_access.sh "$CURRENT" "e2e/steps/$1.steps" "$R/$W/$2.exe" "${@:3}" > "e2e/results/$CURRENT.out"
}
wine_said() { wine_reads "$@" && said "$CURRENT"; }
wine_golden() { wine_client "$1" && golden "$CURRENT"; }
DESKTOP="WINE_DESKTOP=Auri,800x600"

add wine wine_golden wine_controller
# A program that brings no client library of NVDA's loads the one Auri put in the prefix's system
# directories; SSML waited for tells its callback each mark as it is reached.
add wine_client wine_golden wine_client
add wine_client32 wine_golden wine_client32
# In a virtual desktop of Wine's (as games are often run), through a host started on that desktop. What the
# program prints goes to a console there, a window named by its path, which is left out. So is the title
# of the desktop's own window, which is said only when that window is seen before the host is up.
wine_desktop() {
  wine_client wine_controller || return
  grep -E '^(say|brl) |prefix shuts down once' e2e/results/wine_desktop.transcript | grep -v -F -e 'wine_controller.exe' -e 'e2e\resul' -e '"Auri - Wine Desktop"' > e2e/results/wine_desktop.kept
  mv e2e/results/wine_desktop.kept e2e/results/wine_desktop.transcript; golden wine_desktop
}
add wine_desktop "$DESKTOP" wine_desktop
# A form of Windows' own controls: the window and the field, typing, a check box, lists; also in a virtual desktop.
add wine_access wine_said wine_access wine_form
add wine_desktop_access "$DESKTOP" wine_said wine_access wine_form
# Its Wine in a container of namespaces of its own (as Steam's is): the host is started inside. The window
# may be said by its title before that host is up: that line is left out.
wine_container() {
  if ! have nsenter || ! bwrap --unshare-user --dev-bind / / true 2>/dev/null; then skip "wine_container: no user namespace for a container here"; return; fi
  wine_reads wine_access wine_form || return
  only wine_container 'say|cue'; sed -i '2{/^say  "Auri Wine Form"$/d}' e2e/results/wine_container.transcript; golden wine_container
}
add wine_container WINE_WRAP="bwrap --unshare-user --dev-bind / /" wine_container
# What an installer shows: dialogs without a title, one with nothing in it that takes the focus, one whose message
# is a link's. Then a prefix the program makes as it starts, as a user's first program does.
add wine_prompt wine_said wine_prompt wine_prompt
add wine_fresh WINE_FRESH=1 wine_said wine_fresh wine_form
KINDS=$'[presentation]\nread_pages_on_load = false\n[mouse]\ntext_unit = "character"\n'
wine_kinds() { AURI_CONFIG="$(config "$KINDS")" wine_said wine_kinds "$1"; }
for end in "" 32; do
  # Menus, read in the program's process by the library the host has Wine load there.
  add "wine_menu$end" wine_said wine_menu "wine_menu$end"
  # Windows' common controls (a list view with columns, a tree, tabs, a slider) and a message box.
  add "wine_controls$end" wine_said wine_controls "wine_controls$end"
  # A dialog made from a template: its message, a group box, a progress bar heard as it fills.
  add "wine_dialog$end" wine_said wine_dialog "wine_dialog$end"
  # Kinds that take more than their class: passwords, lists that draw their items, a tree's check boxes, a rich
  # edit control, a status bar; object navigation, the pointer, formatting, a balloon.
  add "wine_kinds$end" wine_kinds "wine_kinds$end"
  # A control that draws itself and says what it is through MSAA; a form of UI Automation's controls only (as Qt's and WPF's are).
  add "wine_msaa$end" wine_said wine_msaa "wine_msaa$end"
  add "wine_uia$end" wine_said wine_uia "wine_uia$end"
  # A page through IAccessible2 (as Chromium's and Firefox's are), in focus mode and in browse mode.
  add "wine_ia2${end:+_32}" wine_said wine_ia2 "wine_ia2$end"
  add "wine_ia2_browse${end:+_32}" wine_said wine_ia2_browse "wine_ia2$end"
done
add wine_desktop_kinds "$DESKTOP" wine_kinds wine_kinds

# MSHTML: a page in Wine's Internet Explorer, and a help file in its help viewer. They need wine-gecko's
# installers (fetched once into ~/.cache/auri-e2e, as Wine would fetch them).
GECKO64="${AURI_E2E_GECKO:-$HOME/.cache/auri-e2e/wine-gecko-2.47.4-x86_64.msi}"; GECKO32="${AURI_E2E_GECKO32:-$HOME/.cache/auri-e2e/wine-gecko-2.47.4-x86.msi}"
windows_path() { printf 'Z:%s' "$(printf '%s' "$R/$1" | tr / '\\')"; }
mshtml() { # bits steps program argument
  wine_ready || return
  local gecko="$GECKO64" f; [ "$1" = 32 ] && gecko+=" $GECKO32"
  for f in $gecko; do [ -f "$f" ] || { skip "$CURRENT: no ${f##*/} in ${f%/*}"; return 1; }; done
  WINE_GECKO="$gecko" APP_START_DELAY=20 session e2e/harness/scenario_wine_access.sh "$CURRENT" "e2e/steps/$2.steps" "$3" "$4" > "e2e/results/$CURRENT.out"
}
wine_html() { # bits program
  mshtml "$1" wine_html "$2" "$(windows_path e2e/fixtures/wine_page.html)" || return
  # The window and its page are said together, or one after the other when the page's window comes just after.
  sed -i -E 's/^say  "(.*, window)\. (.*, document)"$/say  "\1"\nsay  "\2"/' "e2e/results/$CURRENT.transcript"; said "$CURRENT"
}
add wine_html wine_html 64 iexplore
add wine_html32 wine_html 32 'C:\Program Files (x86)\Internet Explorer\iexplore.exe'
wine_help() { # bits program
  python3 -I e2e/fixtures/wine_help.py "e2e/results/$CURRENT.d/wine_help.chm" || { bad "$CURRENT: the help file was not written"; return; }
  mshtml "$1" wine_help "$2" "$(windows_path "e2e/results/$CURRENT.d/wine_help.chm")" && said "$CURRENT"
}
add wine_help wine_help 64 hh.exe
add wine_help32 wine_help 32 'C:\windows\syswow64\hh.exe'
