# Auri's own windows, read by Auri.

form() { steps "$CURRENT" "$1" python3 "e2e/fixtures/${2:-gtk3_form}.py"; } # steps [fixture]

# The menu, the settings window (a change is in force and in the file when Apply returns), the shortcuts
# window (a shortcut is added by pressing it, works, is removed), all of it in Turkish, and an interface
# that Auri did not start.
ui() { session e2e/harness/scenario_ui.sh "$1" > "e2e/results/ui_$1.out"; }
out_has() { grep -q "$1" "e2e/results/$CURRENT.out"; }
after_line() { grep -A"$2" "$1" "e2e/results/$CURRENT.out" | grep -Eq "$3"; } # line number-of-lines-after pattern
# Every `heard`, `form` and `icon_wrote` of the scenario came in time.
waited_for_all() { check "everything waited for came" bash -c '! grep "^not " "$1"' _ "e2e/results/$CURRENT.out"; }
ui_menu() {
  ui menu; said ui_menu
  check "Exit in the menu ends Auri" out_has "exit code after Exit in the menu: 0"
  check "and its interface" out_has "interface still running: 0"
}
add ui_menu ui_menu
# The exit options: back, Restart, and Restart in debug mode, which writes a log without a word of the application;
# then a restart and the end asked for in a terminal.
ui_exit() {
  ui exit; sed -i -E 's|/tmp/auri-e2e\.[A-Za-z0-9]+/|/ROOT/|' e2e/results/ui_exit.transcript; said ui_exit
  waited_for_all
  check "debug mode writes what Auri does, and nothing of what applications show, for its user only" bash -c \
    'grep -q "has the focus: yes$" "$1" && grep -q "application in it: 0$" "$1" && grep -q "read it: 600$" "$1"' _ e2e/results/ui_exit.out
  check "a restart ends debug mode" out_has "debug mode after a restart: 1"
  check "the Auri that is restarted ends" out_has "exit code of the Auri that was restarted: 0"
  check "the last one ends too" bash -c '! grep -q "still runs" "$1" && grep -q "interface still running: 0" "$1"' _ e2e/results/ui_exit.out
}
add ui_exit ui_exit
# The icons in the system tray, and the open windows: where there is no tray, and where the bar of the
# window manager is one.
tray_lib() { python3 -c 'import gi; gi.require_version("AyatanaAppIndicator3", "0.1")' 2>/dev/null; }
ui_tray() {
  tray_lib || { skip "$CURRENT: no libayatana-appindicator here"; return; }
  ui tray; said ui_tray
  waited_for_all
  check "the program was told what was chosen" [ "$(grep '^new: ' e2e/results/ui_tray.out | tr '\n' '|')" = "new: Friends|new: online: False|" ]
}
add ui_tray ui_tray
ui_tray_bar() {
  needs i3bar || return
  AURI_E2E_I3=i3_tray.conf ui tray_bar; said ui_tray_bar
  waited_for_all
  check "the icon was clicked" [ "$(grep '^old: ' e2e/results/ui_tray_bar.out | tr '\n' '|')" = "old: left click|old: right click|old: left click|old: left click|" ]
}
add ui_tray_bar ui_tray_bar
# In the language of the session, here one that is written from right to left, with the user's own
# translation before the built-in one.
ui_language() { ui language; said ui_language; }
add ui_language ui_language
# The guide goes to the browser, not to the program that opens HTML files, which may be a reader or an editor.
ui_guide() {
  ui guide
  check "the browser is given the guide, twice" after_line "given to the browser" 1 '^(file://)?RUNTIME/auri-ui/guide-en.html$'
  check "and the program for HTML files nothing" after_line "given to the reader" 1 '^\(no file\)$'
  check "F1 goes to the setting" out_has '^<script>location.hash = "general.language";</script>$'
}
add ui_guide ui_guide
ui_settings() {
  ui settings; said ui_settings
  check "what was applied is in the file" after_line "after Apply" 8 'layout = "laptop"'
  check "and so is what was written in it" out_has "# kept"
  check "starting after sign-in is the autostart entry" after_line "the autostart entry" 6 '^X-MATE-Autostart-Phase=Initialization'
  check "and no value of the file" bash -c '! grep -q start_after_sign_in e2e/results/ui_settings.out'
}
add ui_settings ui_settings
# The field for Auri Agent's API key is there only while there is no key; then one is configured, and can be removed.
ui_agent_key() { ui agent_key; said ui_agent_key; check "the key is in no file and no log" bash -c '! grep -q "stand-in" e2e/results/ui_agent_key.out e2e/results/ui_agent_key.log'; }
add ui_agent_key ui_agent_key
ui_shortcuts() {
  ui shortcuts; said ui_shortcuts
  check "a shortcut that is added is in keymap.toml" after_line "after OK" 8 'gesture = "auri\+f6"'
  check "and gone from it when it is removed" bash -c '! grep -A8 "after removing" e2e/results/ui_shortcuts.out | grep -q "gesture ="'
}
add ui_shortcuts ui_shortcuts
ui_outsider() { ui outsider; said ui_outsider; check "an interface Auri did not start says so and ends" out_has "exit code when not started by Auri: 0"; }
add ui_outsider ui_outsider
# Caps Lock made an Auri key in the settings window while Auri runs, and given back there.
ui_capslock() {
  ui capslock
  local seen; seen="$(grep '^caps' e2e/results/ui_capslock.out | awk '{print $NF}' | tr '\n' ' ')"
  check "Caps Lock does not lock while it is an Auri key, and does again when it is none (saw: $seen)" [ "$seen" = "off on off " ]
  check "it is in the file" after_line "with Caps Lock" 4 '^auri_keys = .*"capslock"'
  check "it reads the title with T" [ "$(grep -c '^say  "Auri GTK3 Fixture"$' e2e/results/ui_capslock.transcript)" = 3 ]
  check "nothing is left behind" bash -c 'grep -q "auri exit code: 0" "$1" && grep -q "saved keyboard description left behind: 0" "$1"' _ e2e/results/ui_capslock.out
}
add ui_capslock ui_capslock

# GTK 4 now and then reports no focus for a window that has just come up: what it says is then said with
# the next key. Both openings are compared as the ordinary one.
one_opening() { python3 - "e2e/results/$1.transcript" "$2" "$3" <<'PY'
import re, sys
path, seen, written = sys.argv[1:]
text = open(path).read()
open(path, "w").write(re.sub(seen, written.replace("\\n", "\n"), text))
PY
}
# The submenu of Remote Access and its settings.
remote_menu() {
  form remote_menu gtk3_widgets
  one_opening remote_menu 'say  "Auri menu, window\. Auri menu, menu\. Settings\.\.\., 1 of 10"\n(?:skip [^\n]*\n)*say  "([^"]*), 2 of 10"' 'say  "Auri menu, window. Auri menu, menu. \1, 2 of 10"'
  said remote_menu
}
add remote_menu APP_START_DELAY=3 KEY_DELAY=0.8 remote_menu

# The speech dictionaries and the symbols: an entry added in a window is spoken at once, and the
# application's dictionary is that of the application the menu was opened from.
ui_dictionaries() {
  form ui_dictionaries; said ui_dictionaries
  check "they are written in NVDA's format, the application's under its name" python3 - e2e/results/ui_dictionaries.out <<'PY'
import sys
out = open(sys.argv[1]).read()
sys.exit(not ("== dictionaries/default.dic\nAda\tCountess\t0\t0" in out and "== dictionaries/applications/gtk3_form.py.dic\nLovelace\tByron\t0\t0" in out))
PY
}
add ui_dictionaries APP_START_DELAY=3 KEY_DELAY=0.8 SHOW_PRONOUNCE=1 ui_dictionaries

# Configuration profiles: one for the application, edited in the settings window and in force there; a manual
# one, activated and deactivated; one for say all; the context menu; rename, delete, the triggers.
ui_profiles() {
  form ui_profiles
  one_opening ui_profiles 'say  "Configuration Profiles, dialog\. New, button"' 'say  "Configuration Profiles, dialog. list. (normal configuration) (editing)"\nsay  "New, button"'
  said ui_profiles
  check "the application's profile holds only what was changed, its trigger follows its name, the deleted one is gone" python3 - e2e/results/ui_profiles.out <<'PY'
import sys
files = {}
for part in open(sys.argv[1]).read().split("== ")[1:]:
    name, _, body = part.partition("\n")
    files[name] = "".join(l + "\n" for l in body.splitlines() if not l.startswith("auri exit code"))
triggers = files.get("profile-triggers.toml", "")
sys.exit(not (files.get("profiles/Forms.toml") == "schema_version = 1\n[presentation]\nshortcut_keys = false\n"
    and files.get("profiles/Say all.toml") == "" and "profiles/Form.toml" not in files and "profiles/Work.toml" not in files
    and '"app:gtk3_form.py" = "Forms"' in triggers and 'sayAll = "Say all"' in triggers and "config.toml" not in files))
PY
}
add ui_profiles APP_START_DELAY=3 KEY_DELAY=0.8 SHOW_PROFILES=1 ui_profiles

# An add-on's package opened as from the file manager is asked about; installed, it runs at once and its key
# works; its documentation, its settings in the window Auri makes of them; disabled; removed.
ui_addons() {
  needs cargo || return
  local package="$R/e2e/results/ui_addons.d/greeter.auri-addon"
  "$AURI" addon pack e2e/fixtures/addon_greeter --out "$package" > e2e/results/ui_addons.build 2>&1 || { bad "the sample add-on could not be packed (e2e/results/ui_addons.build)"; return; }
  PRE_KEYS="\"\$AURI\" addon open $package" form ui_addons; said ui_addons
  check "an add-on that is removed is gone from where add-ons are kept" out_has '^No add-ons are installed\.$'
}
add ui_addons APP_START_DELAY=3 KEY_DELAY=0.8 SHOW_ADDONS=1 ui_addons

# Auri updates itself from a release: the automatic check, the check, the download and the installation asked for in
# the menu. The new Auri writes to a transcript of its own.
ui_update() {
  AURI_SPEECH=recording session e2e/harness/scenario_update.sh ui_update e2e/steps/ui_update.steps -- python3 e2e/fixtures/gtk3_form.py > e2e/results/ui_update.out
  cat e2e/results/ui_update_new.transcript >> e2e/results/ui_update.transcript; rm e2e/results/ui_update_new.transcript
  check "how far the download is can be heard" grep -Eq '^say  "[0-9]+ percent"$' e2e/results/ui_update.transcript
  # Which percentages is a matter of the disk.
  sed -Ei '/^say  "[0-9]+ percent"$/d' e2e/results/ui_update.transcript
  said ui_update
  check "the new version is installed, and its download is gone" bash -c 'grep -q "^after: auri 9\.9\.9$" "$1" && grep -q "^left of the download: 0$" "$1"' _ e2e/results/ui_update.out
}
add ui_update APP_START_DELAY=2 KEY_DELAY=0.8 ui_update

# The speech viewer: turned on by its command (a key of the scenario's key map) and by the Tools menu,
# without taking the keyboard; brought to the front, what was said is read in it.
place_line='^viewer place: [{]"width":[1-9][0-9]*,"height":[1-9][0-9]*,"at":\[-?[0-9]+,-?[0-9]+\],"displays":\[\[[1-9][0-9]*,[1-9][0-9]*\]\][}]$'
speech_viewer() {
  AURI_CONFIG="$(config '')" form speech_viewer; said speech_viewer
  check "its place, its size and the displays' are kept as it closes" grep -Eq "$place_line" e2e/results/speech_viewer.out
  local p=e2e/results/speech_viewer_place.transcript
  check "it opens again where it was put, and as big" bash -c "[ \$(wc -l < $p) = 2 ] && [ \"\$(sed -n 1p $p)\" = \"\$(sed -n 2p $p)\" ]"
}
add speech_viewer KEYMAP=speech_viewer_keymap KEY_DELAY=1.2 SHOW_VIEWER_PLACE=1 speech_viewer
# Shown as Auri starts; its check box cleared, the setting is kept (as the default, it leaves the file).
speech_viewer_startup() {
  AURI_CONFIG="$(config $'[speech_viewer]\nshow_at_startup = true\n')" form speech_viewer_startup; said speech_viewer_startup
  check "its place is kept as Auri ends with it shown" out_has '^viewer place: [{]"width":520,"height":320,"at":\['
  check "its check box is its setting" bash -c 'grep -q "^schema_version" "$1" && ! grep -q show_at_startup "$1"' _ e2e/results/speech_viewer_startup.d/config.toml
}
add speech_viewer_startup KEY_DELAY=1.2 SHOW_VIEWER_PLACE=1 speech_viewer_startup

# The text of the window in a window of its own: read, selected and copied there.
window_text() { AURI_CONFIG="$(config "$QUIET_TOML")" form window_text; said window_text_gtk3; clipboard_is 'This text cannot take focus\.|Second line of static text\.|.*|Ready|'; }
add window_text_gtk3 SHOW_CLIPBOARD=1 KEY_DELAY=1.5 window_text

# Auri Agent asked in its chat, with a stand-in for the model on a local port (nothing leaves the computer).
# In a window that tells a screen reader nothing it recognizes the text and clicks; each application has a
# conversation of its own; in an accessible window it activates an object, and a step that matters is asked about.
TESSDATA="${TESSDATA_PREFIX:-$HOME/.cache/auri-e2e/tessdata}"
needs_ocr() { needs tesseract || return; [ -f "$TESSDATA/eng.traineddata" ] || { skip "$CURRENT: no English data for Tesseract in $TESSDATA"; return 1; }; export TESSDATA_PREFIX="$TESSDATA"; }
agent() { # steps application...
  local file="$1"; shift
  AURI_SPEECH=recording KEY_DELAY=0.8 session e2e/harness/scenario_agent.sh "$CURRENT" "e2e/steps/$file.steps" -- "$@" > "e2e/results/$CURRENT.out"; said "$CURRENT"
}
agent_game() { needs_ocr && agent agent_game env NO_AT_BRIDGE=1 python3 e2e/fixtures/agent_game.py; }
agent_apps() { needs_ocr && agent agent_apps sh -c '(python3 e2e/fixtures/gtk3_form.py &); sleep 2; exec env NO_AT_BRIDGE=1 python3 e2e/fixtures/agent_game.py'; }
add agent_game agent_game
add agent_apps agent_apps
add agent_form agent agent_form python3 e2e/fixtures/gtk3_form.py
add tr_agent_form AGENT_CONFIG=$'[general]\nlanguage = "tr"' agent agent_form python3 e2e/fixtures/gtk3_form.py
