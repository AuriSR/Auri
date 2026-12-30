#!/usr/bin/env bash
# Auri's own windows with the real binaries: the menu, the settings window,
# the shortcuts window. Runs inside session.sh --wm, silent.
# usage: scenario_ui.sh <menu|exit|tray|tray_bar|language|guide|settings|agent_key|shortcuts|capslock|outsider>
set -u
# Types keys and starts programs: only ever inside the isolated session.
[ -n "${AURI_E2E_ROOT:-}" ] || { echo "$0: not inside the isolated session (use e2e/harness/session.sh)" >&2; exit 97; }
{ [ "${DISPLAY:-}" != ":0" ] || [ "${AURI_E2E_ALLOW_DISPLAY0:-0}" = 1 ]; } || { echo "$0: refusing to use display :0" >&2; exit 97; }
# Wait for a process to end, but not forever: one that does not end is killed and reported.
await_exit() { local n=0; while kill -0 "$1" 2>/dev/null && [ "$n" -lt 150 ]; do sleep 0.1; n=$((n+1)); done
  if kill -0 "$1" 2>/dev/null; then echo "$0: process $1 did not exit within 15 seconds; killing it" >&2; kill -9 "$1"; fi; wait "$1"; }
E="$(cd "$(dirname "$0")/.." && pwd)"; AURI="${AURI_BIN:-$E/../target/release/auri}"; OUT="$E/results"; mkdir -p "$OUT"
MODE="$1"; NAME="ui_$MODE"
CONF="$XDG_CONFIG_HOME/auri"; mkdir -p "$CONF"
auri_start() { "$AURI" run --speech recording --transcript "$OUT/$NAME.transcript" --stats-file "$OUT/$NAME.stats.json" --log-level "${AURI_LOG:-warn}" "$@" 2>"$OUT/$NAME.log" & AURI_PID=$!; sleep 2; }
key() { for k in "$@"; do xdotool key "$k"; sleep "${KEY_DELAY:-0.7}"; done; }
auri() { xdotool keydown Insert; sleep 0.05; shift 0; for k in "$@"; do xdotool key "$k"; sleep 0.08; done; xdotool keyup Insert; sleep "${OPEN_DELAY:-1.5}"; }
# Wait until this was said as often as this, and say so when it was not.
heard() { local n=0; while [ "$(grep -c "^say  \"$2" "$OUT/$NAME.transcript")" -lt "$1" ]; do
  [ "$n" -lt 200 ] || { echo "not heard $1 times: $2"; return; }; sleep 0.1; n=$((n+1)); done; }
# The application was said as often as this, and has the keyboard.
form() { local n=0; heard "$1" "Auri GTK3 Fixture, window"
  until xdotool getwindowfocus getwindowname 2>/dev/null | grep -q "Auri GTK3 Fixture"; do
    [ "$n" -lt 100 ] || { echo "not heard $1 times: the keyboard is elsewhere"; return; }; sleep 0.1; n=$((n+1)); done; }
# Start the program with an icon in the system tray; and wait until it wrote this as often as this.
icon() { ICON_SAID="$OUT/$NAME.icon"; : > "$ICON_SAID"; python3 "$E/fixtures/tray_icons.py" "$1" > "$ICON_SAID" 2>/dev/null & ICON=$!; }
icon_wrote() { local n=0; while [ "$(grep -c "$2" "$OUT/$NAME.icon")" -lt "$1" ]; do
  [ "$n" -lt 200 ] || { echo "not written $1 times: $2"; return; }; sleep 0.1; n=$((n+1)); done; }
show() { echo "--- $1"; if [ -f "$2" ]; then cat "$2"; else echo "(no file)"; fi; }
# The interface processes of this session: those whose environment names its
# root. Those of the user's own Auri are never counted and never ended.
ours_ui() { local p; for p in $(pgrep -x auri-ui); do
  tr '\0' '\n' < "/proc/$p/environ" 2>/dev/null | grep -qxF "AURI_E2E_ROOT=$AURI_E2E_ROOT" && echo "$p"; done; }
python3 "$E/fixtures/gtk3_form.py" >/dev/null 2>&1 & A=$!; sleep 3
case "$MODE" in
  menu)
    auri_start
    OPEN_DELAY=4 auri n           # the menu, from the application (the interface starts for the first time)
    key Down Down Down Down Down Down Down Down Down Down # through the items, around the end
    key Up                            # and back around
    key s                             # first letter: Settings
    key k                             # a letter no item starts with: nothing
    key Escape                        # closes; focus is the application's again
    key Tab                           # the application has the keyboard
    auri n
    key h Return                      # Help: NVDA's submenu, on its user guide
    key a Return                      # About in it
    key Return                        # close it
    auri n
    key r r Return                    # reset (after Remote Access): asks
    key Return                        # No is the default: nothing happens
    auri n
    key e Return                      # Exit: asks what to do
    key Escape
    auri n; key e Return Return       # Exit, and in the window again
    await_exit $AURI_PID; echo "auri exit code after Exit in the menu: $?"
    echo "interface still running: $(ours_ui | wc -l)" ;;
  exit)
    # The Auri that comes writes where the one before it did: a pipe has what both say. It is held open here,
    # because the new one opens it only once the old one is gone.
    PIPE="$AURI_E2E_ROOT/said"; mkfifo "$PIPE"; cat "$PIPE" > "$OUT/$NAME.transcript" & SAID=$!
    exec 3> "$PIPE"
    "$AURI" run --speech recording --transcript "$PIPE" --log-level "${AURI_LOG:-warn}" 2>"$OUT/$NAME.log" 3>&- & AURI_PID=$!
    form 1
    OPEN_DELAY=0 auri q; heard 1 "Exit Auri, dialog" # asks what to do
    key Escape; form 2                # nothing: back in the application
    OPEN_DELAY=0 auri q; heard 2 "Exit Auri, dialog"
    key Down; heard 1 "Restart"; key Return
    await_exit $AURI_PID; echo "exit code of the Auri that was restarted: $?"
    heard 2 "Auri ready"; form 3
    key Tab; heard 1 "Password"       # the new Auri reads
    "$AURI" restart                   # and is restarted from a terminal
    heard 3 "Auri ready"; form 4
    key Tab; heard 1 "Notifications"
    OPEN_DELAY=0 auri control+q       # and by its key, which asks nothing
    heard 4 "Auri ready"; form 5
    OPEN_DELAY=0 auri q; heard 3 "Exit Auri, dialog"
    key Down Down; heard 1 "Restart in debug mode"; key Return
    heard 1 "Debug mode\."; form 6 # it says where the log is
    key shift+Tab; heard 2 "Password"
    DEBUG="$XDG_STATE_HOME/auri/auri-debug.log"
    echo "the log says what has the focus: $(grep -c 'role=PasswordEntry' "$DEBUG" | sed 's/^[1-9][0-9]*$/yes/')"
    echo "words of the application in it: $(grep -Eic 'lovelace|notifications|play sound' "$DEBUG")"
    echo "who may read it: $(stat -c %a "$DEBUG")"
    "$AURI" restart; heard 6 "Auri ready"; form 7
    echo "debug mode after a restart: $(grep -c "Debug mode\." "$OUT/$NAME.transcript")"
    "$AURI" quit                      # which asks nothing
    exec 3>&-                         # the pipe ends with the last Auri
    n=0; while kill -0 $SAID 2>/dev/null && [ "$n" -lt 150 ]; do sleep 0.1; n=$((n+1)); done
    kill $SAID 2>/dev/null && echo "an Auri still runs"
    echo "interface still running: $(ours_ui | wc -l)" ;;
  tray)
    # No system tray here: Auri keeps the list of the icons, from the first time they are asked for.
    icon new; icon_wrote 1 "^ready$"
    auri_start; form 1
    OPEN_DELAY=0 auri F11; heard 1 "System tray list, window" # the icons: Chat
    key Menu; heard 1 "Chat, window"  # its menu, at Online
    key Down Right; heard 1 "Rooms, menu" # past the line between: Rooms, and what is in it: Friends
    key Left Down                     # back on Rooms; Call, which is unavailable
    key Up Right; heard 2 "Rooms, menu"
    key Return; icon_wrote 1 "Friends"; form 2 # the program is told, and the menu goes
    OPEN_DELAY=0 auri F11; heard 2 "System tray list, window"
    key Return; heard 2 "Chat, window" # the left click: this program has nothing but its menu
    key Return; icon_wrote 1 "online: False"; form 3 # Online is switched off
    OPEN_DELAY=0 auri F11; heard 3 "System tray list, window"
    key Return; heard 3 "Chat, window" # it is off
    key Escape; form 4
    OPEN_DELAY=0 auri F11 F11; heard 1 "Open windows, window" # pressed twice
    key Return; form 5                # back to the application
    key Tab; heard 1 "Password"
    kill $ICON; await_exit $ICON 2>/dev/null
    OPEN_DELAY=0 auri F11; heard 1 "System tray list, alert" # its program ended: there are none
    key Return; form 6
    kill -TERM $AURI_PID; await_exit $AURI_PID; echo "auri exit code: $?"
    cat "$ICON_SAID" ;;
  tray_bar)
    # The bar of the window manager takes in the old kind of icons, which are clicked with the pointer.
    icon old; icon_wrote 1 "^ready$"
    auri_start; form 1
    OPEN_DELAY=0 auri F11; heard 1 "System tray list" # the icons: Mail
    key Return; icon_wrote 1 "left click"; form 2
    OPEN_DELAY=0 auri F11; heard 2 "System tray list"
    key Menu; icon_wrote 1 "right click"; form 3
    OPEN_DELAY=0 auri F11; heard 3 "System tray list"
    key Tab; heard 1 "Left click"
    key Tab; heard 1 "Left double click"
    key Return; icon_wrote 3 "left click"; form 4
    kill $ICON
    kill -TERM $AURI_PID; await_exit $AURI_PID; echo "auri exit code: $?"
    cat "$ICON_SAID" ;;
  language)
    # A session in Arabic, and a translation the user works on, with one text in it.
    mkdir -p "$CONF/translations"
    printf 'msgid ""\nmsgstr ""\n"Language: ar\\n"\n\nmsgid "Auri ready"\nmsgstr "Auri, my own words"\n' > "$CONF/translations/ar.po"
    export LC_ALL=ar_EG.UTF-8
    auri_start
    OPEN_DELAY=4 auri n
    key Down Left                     # Speech dictionaries: the submenu opens to the left
    key Right                         # and closes to the right
    key Escape
    auri n
    key Return                        # Settings...
    sleep 1
    key Tab                           # the language: that of the session
    key Escape
    kill -TERM $AURI_PID; await_exit $AURI_PID; echo "auri exit code: $?" ;;
  guide)
    # A browser, and another program that the desktop opens HTML files with: each writes down what it was given.
    APPS="$XDG_DATA_HOME/applications"; mkdir -p "$APPS"
    for app in browser reader; do
      printf '#!/bin/sh\necho "$1" >> "%s"\n' "$OUT/$NAME.$app" > "$HOME/$app"; chmod +x "$HOME/$app"; rm -f "$OUT/$NAME.$app"
      printf '[Desktop Entry]\nType=Application\nName=%s\nExec=%s %%u\nMimeType=text/html;x-scheme-handler/https;\n' "$app" "$HOME/$app" > "$APPS/$app.desktop"
    done
    printf '[Default Applications]\ntext/html=reader.desktop\nx-scheme-handler/https=browser.desktop\n' > "$XDG_CONFIG_HOME/mimeapps.list"
    auri_start
    OPEN_DELAY=4 auri n
    key h Return Return               # Help, User Guide
    sleep 1
    auri n
    key Return                        # Settings...
    sleep 1
    key Tab F1                        # the guide at the setting with the focus
    sleep 1
    key Escape
    for app in browser reader; do show "given to the $app" "$OUT/$NAME.$app" | sed "s,$XDG_RUNTIME_DIR,RUNTIME,"; done
    grep -o '<script>.*</script>' "$XDG_RUNTIME_DIR/auri-ui/guide-en.html"
    kill -TERM $AURI_PID; await_exit $AURI_PID; echo "auri exit code: $?" ;;
  settings)
    printf '# kept\n[keyboard]\necho = "words"\n' > "$CONF/config.toml"
    auri_start
    key Tab Tab                       # Play sound: a check box in a group
    auri n
    key Return                        # Settings...
    sleep 1
    key Down                          # Speech: the panel follows the list
    key Tab Tab Tab Tab Tab           # into the panel: the synthesizer and its button, a drop-down, a field, a slider
    key Right                         # the slider moves
    key Tab Tab Tab Tab Tab Tab Tab   # the other controls of the panel
    key control+Tab                   # the next category, from inside a panel: focus goes into it
    key Tab Tab Tab Tab               # the three Auri keys, then the layout
    key alt+Down alt+Up               # the drop-down opens with Alt+Down and closes with Alt+Up
    key alt+Down l d Down Return      # the list opens on what is chosen; a letter goes to a choice, Down to the next: laptop
    key Tab Tab                       # typing echo, the key press timeout
    key control+Tab                   # Objects and Auri Cursor
    key space                         # containers are no longer to be announced
    key control+s                     # Apply: in force and saved, the window stays
    sleep 1
    show "config.toml after Apply" "$CONF/config.toml"
    key control+Tab                   # on to Browse Mode
    key shift+Tab                     # back into the list of categories
    key Escape                        # Cancel
    key shift+Tab Tab                 # the application: the group is no longer announced
    auri Up                           # the desktop key for the line is no command in the laptop layout
    auri l                            # the laptop one is
    auri n; key Return; sleep 1   # Settings again
    key Down Down Tab Tab             # Keyboard: the first Auri key
    key space Tab space               # both that are on, off
    key Return                        # OK: refused, one key must stay
    key Return                        # the message is closed
    key Escape
    auri n; key Return; sleep 1       # Settings again: General
    key Tab Tab Tab Tab Tab Tab Tab Tab # the language, the exit options, start and exit, the folder of the debug log and its button, the display, the speech viewer, starting after sign-in
    key space control+s; sleep 1      # Apply: the desktop starts Auri as the user signs in
    show "the autostart entry" "$XDG_CONFIG_HOME/autostart/auri.desktop"
    key Escape
    auri control+k                    # NVDA+Control+K: the settings, on Keyboard
    key Escape
    kill -TERM $AURI_PID; await_exit $AURI_PID; echo "auri exit code: $?"
    show "config.toml at the end" "$CONF/config.toml" ;;
  agent_key)
    # The API key of Auri Agent, in memory only here: typed, then there to be removed, and typed again.
    printf '[agent]\nenabled = true\nprovider = "openai"\n' > "$CONF/config.toml"
    unset OPENAI_API_KEY
    export AURI_AGENT_KEYRING=off
    auri_start
    auri n; key Return; sleep 1       # Settings
    key End Up Tab Tab                # Auri Agent, the last but one: the provider
    key alt+k                         # the field for the key
    xdotool type --delay 80 "stand-in"; sleep 0.5
    key Return                        # kept: said, and the button that removes it is in the field's place
    key Return shift+Tab Tab
    key Return Return                 # asked; No is the default
    key Return shift+Tab Return       # Yes
    key Return shift+Tab Tab          # the field is there again
    key Escape
    show "config.toml at the end" "$CONF/config.toml"
    kill -TERM $AURI_PID; await_exit $AURI_PID; echo "auri exit code: $?" ;;
  shortcuts)
    auri_start
    auri n
    key i Return                      # Input gestures...: the tree has the focus, on its first category
    sleep 1.5
    key Down Right Right Left Left    # a category: opened, into it, back to it, closed
    key shift+Tab                     # the filter
    xdotool type --delay 80 "status"; sleep 0.8   # one command is left, its category open
    key Tab Down                      # into the tree, to the command
    key Tab                           # Add
    key Return                        # Add: an item asks for the gesture, Auri waits for it
    sleep 0.8
    xdotool keydown Insert; sleep 0.05; xdotool key F6; sleep 0.1; xdotool keyup Insert; sleep 1.2
    key Tab Return                    # for which keyboards: all layouts; the new one has the focus
    sleep 0.8
    key Return                        # OK (Enter anywhere but on a button)
    sleep 1
    show "keymap.toml after OK" "$CONF/keymap.toml"
    auri F6                           # the new shortcut runs the command
    auri n; key i Return; sleep 1.5
    key shift+Tab
    xdotool type --delay 80 "status"; sleep 0.8
    key Tab Down Right Right          # the command, opened, its first gesture
    key Down Down                     # the one that was added
    key Delete                        # removed: back on the command
    key Tab                           # Add
    key Return                        # the same shortcut once more ...
    sleep 0.8
    xdotool keydown Insert; sleep 0.05; xdotool key t; sleep 0.1; xdotool keyup Insert; sleep 1.2
    key Tab Return                    # ... but one that another command has: asked
    key Return                        # No is the default: nothing changes
    key Tab Tab                       # Add, then Reset to factory defaults (Change and Remove are off on a command)
    key Return                        # Reset: asked
    key shift+Tab Return              # Yes
    key Return                        # OK
    sleep 1
    show "keymap.toml after removing and resetting" "$CONF/keymap.toml"
    auri F6                           # no longer a command
    kill -TERM $AURI_PID; await_exit $AURI_PID; echo "auri exit code: $?" ;;
  capslock)
    # Caps Lock becomes an Auri key while Auri runs, and stops being one: the
    # keyboard backend is started anew each time, and the lock is the user's again.
    caps() { xset q | grep -o 'Caps Lock: *[a-z]*' | awk '{print $3}'; }
    auri_start
    auri n; key Return; sleep 1   # Settings
    key Down Down Tab Tab Tab Tab     # Keyboard: Caps lock
    key space                         # on
    key control+s; sleep 2            # Apply
    show "config.toml with Caps Lock" "$CONF/config.toml"
    key Escape
    xdotool key Caps_Lock; sleep 0.8; echo "caps after one press while it is an Auri key: $(caps)"
    xdotool keydown Caps_Lock; sleep 0.05; xdotool key t; sleep 0.1; xdotool keyup Caps_Lock; sleep 1   # Caps Lock+T: the title
    auri t                            # Insert still is one too
    auri n; key Return; sleep 1
    key Down Down Tab Tab Tab Tab space   # Caps lock off again
    key Return; sleep 2               # OK
    xdotool key Caps_Lock; sleep 0.8; echo "caps after one press when it is no longer an Auri key: $(caps)"
    xdotool key Caps_Lock; sleep 0.5; echo "caps after a second press: $(caps)"
    auri t
    kill -TERM $AURI_PID; await_exit $AURI_PID; echo "auri exit code: $?"
    echo "saved keyboard description left behind: $(ls "$XDG_RUNTIME_DIR/auri" 2>/dev/null | grep -c 'keymap-.*xkb$')" ;;
  outsider)
    # Auri has not started its interface. One that is started by hand is
    # not Auri's: it may not configure, says so, and ends.
    auri_start --no-interface
    AURI_UI="${AURI_UI_BIN:-$E/../target/release/auri-ui}"
    "$AURI_UI" --settings 2>"$OUT/$NAME.ui.err" & UI=$!; sleep 5
    key Return
    await_exit $UI; echo "auri-ui exit code when not started by Auri: $?"
    grep "auri-ui:" "$OUT/$NAME.ui.err"
    # The menu still opens: Auri starts its interface when it is first asked for.
    OPEN_DELAY=5 auri n
    key Escape
    kill -TERM $AURI_PID; await_exit $AURI_PID; echo "auri exit code: $?" ;;
esac
kill $A 2>/dev/null
for p in $(ours_ui); do kill "$p" 2>/dev/null; done
exit 0
