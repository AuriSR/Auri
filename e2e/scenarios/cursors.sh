# The Auri Cursor, the Touch Cursor, the mouse; what is on the screen for those who see it, and braille.

app() { steps "$CURRENT" "$1" python3 "e2e/fixtures/$2.py"; } # steps fixture

# A window of controls in object and screen review, with find and a click; the Touch Cursor, and the
# object under the mouse. Terminals are in terminal.sh.
cursors() { app "$1" gtk3_widgets; said "$CURRENT"; }
add review_gtk3 cursors review_gtk3
add cursors_gtk3 KEY_DELAY=0.3 cursors cursors_gtk3

# What is under the pointer is said as it moves, its new shape, and the left button locked and let go.
# GTK 4 knows no places on the screen: its windows are placed where the X server has them.
mouse() { AURI_CONFIG="$(config $'[mouse]\nreport_shape = true\n')" app mouse "$1"; said "$CURRENT"; }
add mouse KEY_DELAY=0.8 mouse gtk3_form
add mouse_gtk4 KEY_DELAY=0.8 mouse gtk4_form

# The Screen Curtain as the X server's gamma ramps: its keys once, twice and three times, then the warning
# before it. Killed with the curtain up, its guard shows the screen again; killed with its guard, the next Auri does.
GAMMA_ONE="xrandr --output screen --gamma 1:1:1"
screen_curtain() { AURI_CONFIG="$(config $'[screen_curtain]\nwarn_on_load = false\n')" app screen_curtain gtk3_form; said screen_curtain; golden screen_curtain_gamma; }
add screen_curtain KEY_DELAY=1.2 PRE_KEYS="$GAMMA_ONE" screen_curtain
screen_curtain_warning() { app screen_curtain_warning gtk3_form; said screen_curtain_warning; golden screen_curtain_warning_gamma; }
add screen_curtain_warning KEY_DELAY=1.5 SETTLE=1 PRE_KEYS="$GAMMA_ONE" screen_curtain_warning
screen_curtain_guard() { session e2e/harness/curtain_guard.sh > e2e/results/screen_curtain_guard.transcript; golden screen_curtain_guard; }
add screen_curtain_guard screen_curtain_guard

# The Visual Highlight: shaped windows around the focus and the navigator object. LibreOffice tells the
# places of its cells too high by its menu bar.
HIGHLIGHT=$'[visual_highlight]\nenabled = true\n'
highlight() { AURI_CONFIG="$(config "$HIGHLIGHT")" app visual_highlight "$1"; golden "${CURRENT}_frames"; }
add visual_highlight_gtk3 KEY_DELAY=1.0 highlight gtk3_form
add visual_highlight_gtk4 KEY_DELAY=1.0 highlight gtk4_form
highlight_calc() {
  needs_libreoffice || return
  AURI_CONFIG="$(config "$HIGHLIGHT")" steps visual_highlight_calc visual_highlight_calc e2e/harness/libreoffice.sh calc; golden visual_highlight_calc_frames
}
add visual_highlight_calc APP_START_DELAY=6 KEY_DELAY=1 highlight_calc

# Content recognition with Tesseract: text that cannot take the focus, recognized where it is on the screen.
ocr() { needs_ocr || return; app "$1" "$2"; said "$1"; }
add ocr KEY_DELAY=3.0 ocr ocr gtk3_form
add ocr_gtk4 KEY_DELAY=3.0 ocr ocr_gtk4 gtk4_form

# A display of 40 cells (a stand-in for BRLTTY's server): what is shown of the focus and of the caret's
# line, and what the display's keys do. The cursor does not blink, which would depend on timing.
braille() {
  AURI_CONFIG="$(config $'[braille]\ncursor_blink = false\n')" app braille gtk3_form; said braille
  check "the display has what was shown last" bash -c \
    'last="$(grep "^brl " "$1" | tail -n 1 | sed "s/^.*\" //")"; [ -n "$last" ] && [ "$last" = "$(tail -n 1 "$2")" ]' _ e2e/results/braille.transcript e2e/results/braille.display
}
add braille BRAILLE=1 KEEP=brl KEY_DELAY=0.7 braille
