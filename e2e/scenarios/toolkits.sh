# GTK 3, GTK 4, Qt 6 and wxWidgets: the focus moved with Tab, controls, dialogs, notices.

tab_through() { # name tabs back-tabs application...
  local name="$1" tabs="$2" back="$3"; shift 3
  session e2e/harness/scenario_tab.sh "$name" "$tabs" "$back" -- "$@" > "e2e/results/$name.out"; golden "$name"
}
add gtk3 tab_through gtk3 3 2 python3 e2e/fixtures/gtk3_form.py
add gtk4 tab_through gtk4 3 2 python3 e2e/fixtures/gtk4_form.py
add qt6  tab_through qt6  4 3 python3 e2e/fixtures/qt6_form.py

application() { steps "$1" "$2" python3 "e2e/fixtures/$3.py"; said "$1"; } # name steps fixture

# Toggling, sliding, choosing, expanding, switching tabs, moving through a list or a tree, a button
# that renames itself, the menu bar. In Turkish, Auri's words are Turkish and the application's stay.
# A dialog says what it asks when it opens; a row of a table is read whole.
for t in gtk3 gtk4 qt6; do
  add "${t}_widgets" application "${t}_widgets" "${t}_widgets" "${t}_widgets"
  add "${t}_dialogs" KEY_DELAY=0.7 application "${t}_dialogs" dialogs "${t}_dialogs"
  add "${t}_notices" KEY_DELAY=0.7 notices "$t"
done
tr_gtk3_widgets() { AURI_CONFIG="$(config $'[general]\nlanguage = "tr"\n')" application tr_gtk3_widgets gtk3_widgets gtk3_widgets; }
add tr_gtk3_widgets tr_gtk3_widgets

# What happens away from the focus: a status bar read on request, a message bar, a progress bar,
# an announcement. Which step of the progress is caught first depends on timing.
notices() {
  steps "${1}_notices" notices python3 "e2e/fixtures/${1}_notices.py"
  sed -i -E 's/Copying, [0-9]+ percent/Copying, N percent/' "e2e/results/${1}_notices.transcript"; said "${1}_notices"
}

wx_dialogs() {
  needs wx-config g++ || return
  # shellcheck disable=SC2046 # the flags are words
  g++ e2e/fixtures/wx_dialogs.cpp $(wx-config --cxxflags --libs core,base,adv) -o e2e/results/wx_dialogs.d/wx_dialogs > e2e/results/wx_dialogs.build 2>&1 \
    || { bad "wx_dialogs does not build (e2e/results/wx_dialogs.build)"; return; }
  steps wx_dialogs dialogs e2e/results/wx_dialogs.d/wx_dialogs; said wx_dialogs
}
add wx_dialogs KEY_DELAY=0.7 wx_dialogs

# Fields that are only read: each toolkit tells of them in its own way, one not at all.
read_only() { steps "read_only_$1" read_only python3 e2e/fixtures/read_only.py "$1"; said "read_only_$1"; }
for t in gtk3 gtk4 qt6; do add "read_only_$t" KEY_DELAY=0.8 read_only "$t"; done

# A letter in a list of GTK 3 goes to the next item it begins: GTK itself does not do that.
add gtk3_lists KEY_DELAY=0.5 application gtk3_lists gtk3_lists gtk3_lists

# GTK 3's dialog for opening a file: a folder that is entered puts other rows into the list, which are said.
add open_folder_gtk3 KEY_DELAY=0.8 application open_folder_gtk3 open_folder gtk3_open
# Speak command keys (Auri+4): the name of a key that types nothing, before what it does; not when off.
add command_keys KEY_DELAY=0.8 application command_keys command_keys gtk3_widgets
# Going back through what Auri said, with the keys that need no Auri key: said again, collected, listed, copied.
said_before() { application said_before said_before gtk3_widgets; check "something was copied" grep -q '^clipboard: .' e2e/results/said_before.out; }
add said_before KEY_DELAY=0.8 SHOW_CLIPBOARD=1 said_before
# A window that offers nothing through AT-SPI (as mpv's or a game's) has the focus itself: its title
# is said. The form is started apart, so that it is no child of the window's process.
plain_window() {
  steps plain_window plain_window sh -c '(python3 e2e/fixtures/gtk3_form.py &); sleep 2; exec python3 e2e/fixtures/plain_window.py'
  said plain_window
}
add plain_window KEY_DELAY=1 plain_window

# Pages of WebKitGTK in a window of GTK 3: one written in as a whole (Evolution's message) is one
# field, one that is only read is in browse mode, and a form's fields are found.
webkit() { # name html [read]
  python3 -c 'import gi; gi.require_version("WebKit2", "4.1")' 2>/dev/null || { skip "$1: no WebKitGTK 4.1 for Python here"; return; }
  steps "$1" "$1" python3 e2e/fixtures/webkit_editor.py "${@:2}"; said "$1"
}
add webkit_editor webkit webkit_editor '<div>One line</div><div>Two</div>'
add webkit_page webkit webkit_page '<h2>News</h2><p>One <a href="x">line</a></p><p>Two</p>' read
add webkit_form webkit webkit_form '<p>Where from?</p><p><input aria-label="Town"></p><p><input aria-label="Street"></p><p>End</p>' read
