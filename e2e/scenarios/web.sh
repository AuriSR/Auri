# Browse mode and focus mode in web pages, in Chromium here and in Firefox in its
# container (the group firefox): the same pages, the same keys.

# A page of e2e/fixtures/pages/ in Chromium, the pointer clicked on it first (CLICK) so that it has the focus.
# Auri starts before the browser, which tells of its pages only to a screen reader that runs already.
chromium() { # name steps page
  needs chromium || return
  AURI_FIRST=1 APP_START_DELAY=8 PRE_KEYS="${CLICK:+xdotool mousemove $CLICK click 1}" steps "$1" "$2" \
    e2e/harness/browser.sh chromium --hide-procs "file://$R/e2e/fixtures/pages/$3"
}
FIREFOX_IMAGE="${AURI_E2E_IMAGE:-auri-firefox}"
firefox() { # name steps page
  docker image inspect "$FIREFOX_IMAGE" >/dev/null 2>&1 || { skip "$1: no image $FIREFOX_IMAGE (docker build -t $FIREFOX_IMAGE e2e/harness/firefox-container)"; return 1; }
  local variables=("KEY_DELAY=$KEY_DELAY" "SETTLE=${SETTLE:-0}" "PRE_KEYS=${CLICK:+xdotool mousemove $CLICK click 1}")
  [ -n "${AURI_CONFIG:-}" ] && variables+=("AURI_CONFIG=/work${AURI_CONFIG#"$R"}")
  [ -n "${AURI_LOG:-}" ] && variables+=("AURI_LOG=$AURI_LOG")
  [ -n "${BRAILLE:-}" ] && variables+=("BRAILLE=$BRAILLE")
  [ -n "${AURI_BIN:-}" ] && variables+=("AURI_BIN=/work/$(realpath --relative-to="$R" "$AURI_BIN")")
  e2e/harness/firefox-container/steps.sh "$1" "e2e/steps/$2.steps" "$3" "${variables[@]}" > "e2e/results/$1.out" 2>&1
  # What Firefox reports while it starts varies: compared from where the page is announced, which is
  # said in two pieces when Firefox tells its title after it.
  title_joined "$1"
  from_line "$1" '^say  "Auri Web .*, document"'
}
title_joined() {
  awk '/^say  "document"$/ {alone=1} alone && /^say  "Auri Web [^",—]*"$/ {sub(/"$/, ", document\""); alone=0} {print}' "e2e/results/$1.transcript" > "e2e/results/$1.kept"
  mv "e2e/results/$1.kept" "e2e/results/$1.transcript"
}
from_line() { sed -n "/$2/,\$p" "e2e/results/$1.transcript" > "e2e/results/$1.kept"; mv "e2e/results/$1.kept" "e2e/results/$1.transcript"; }

# A page is read from its top when it has loaded: where the scenario is not about that, it is off.
page() { # browser scenario page
  local n="$1_$2"
  [ -n "${READS_ON_LOAD:-}" ] || export AURI_CONFIG="${AURI_CONFIG:-$(config "$QUIET_TOML")}"
  "$1" "$n" "web_$2" "$3" || return
  if declare -F "before_$2" >/dev/null; then "before_$2" "$1"; fi
  said "$n"
  if declare -F "after_$2" >/dev/null; then "after_$2" "$1"; fi
}
web() { # scenario page click delay [VARIABLE=value...]
  add "chromium_$1" "CLICK=$3" "KEY_DELAY=$4" "${@:5}" page chromium "$1" "$2"
  GROUP=firefox add "firefox_$1" "CLICK=$3" "KEY_DELAY=$4" "${@:5}" page firefox "$1" "$2"
}

# Single keys, reading piece by piece, the modes, activation.
web browse article.html "500 600" 0.7
# Read when it has loaded, then by line, word and character; selecting and copying; the list of
# elements; looking for text; Tab from the reading; Escape.
web text article.html "500 600" 0.7 READS_ON_LOAD=1 SHOW_CLIPBOARD=1
after_text() { [ "$1" = firefox ] || clipboard_is 'Auri reads pages in browse mode, one piece at a time\.|*'; }
# The list of elements and Find as windows of Auri's interface: the kinds, the filter, a letter,
# Activate and Move to; a text found and not found, capitals, the history; back in the page.
web dialogs article.html "500 600" 1.0
# Fields that are only read, and a check box that is.
web read_only read_only.html "500 700" 0.8
# Paragraphs, a phrase and a link in languages of their own: what is said, and the language each part is spoken in.
web phrases phrases.html "500 700" 0.8 AURI_LOG=debug
after_phrases() {
  check "each part is spoken in its language" [ "$(sed -n 's/.*of its own languages=//p' "e2e/results/$1_phrases.log" | tail -5 | tr '\n' '|')" = "$LANGUAGES_SAID" ]
}
LANGUAGES_SAID="- en|en|tr|en tr en|en fr en - de|"
# On a braille display: the lists, the table, the landmarks and the quote where they start and end.
web braille braille.html "500 700" 0.8 BRAILLE=1 KEEP=brl
# Formulas: in words where they stand and in braille, gone into, moved in, copied and left.
add chromium_math CLICK="500 600" KEY_DELAY=0.8 BRAILLE=1 KEEP=brl page chromium math math.html
GROUP=firefox add firefox_math CLICK="500 600" KEY_DELAY=0.8 page firefox math math.html
# Sliders: the words a page gives for a value (the time of a seek bar) are what is said.
web sliders sliders.html "500 700" 0.8
# Live regions: a status replaced, a chat log, an atomic score, an assertive alarm; nothing for a
# region that is not live, one that tells of removals only, or a busy one; a live field typed into.
web live live.html "500 700" 1.0
# A rich text editor, as chat sites have: its paragraphs read as one text, a picture by its name;
# typing, deleting, the caret by character, word and line, a new paragraph, a selection.
web editor editor.html "500 700" 0.8
# Links in headings and in cells: said as links by what goes to their holder, and followed from there.
web links links.html "900 700" 1.2
# A search field with suggestions, combo boxes (one with 3,000 items), a button that expands; a table;
# the keys browse mode leaves to the page: a link's context menu, Alt+Down on a combo box (focus mode
# until it closes), Tab past the last element.
for s in controls table keys; do web "$s" controls.html "500 700" 0.8; done
# Clickable, vertically aligned paragraphs, same and different style (NVDA's own test of it),
# references, paragraphs of text by NVDA's rule, layout tables, the long description. These have no
# keys in NVDA: the scenario's key map gives them some.
web quicknav quicknav.html "900 700" 0.8 SETTLE=3 KEYMAP=quicknav_keymap
before_quicknav() {
  [ "$1" = firefox ] || return 0
  # The long description opens in a tab of its own, said as it comes: that it came is checked, and the comparison ends before it.
  check "the long description of an image is shown" grep -q '^say  "Auri Web Article, document"' e2e/results/firefox_quicknav.transcript
  sed -i '/^say  "Chart, image"/q' e2e/results/firefox_quicknav.transcript
}
# A page read when it has loaded, loaded again and read from where the reading was; a link to a place
# in the page; a dialog read as a document of its own; the find bar's match, where the reading is when
# the focus comes back.
web pages places.html "500 600" 0.8 READS_ON_LOAD=1
# Text right inside a block that also holds blocks, read where it stands; native selection mode: the
# page's own selection follows, and the browser copies it.
web mixed mixed.html "500 700" 0.7 SHOW_CLIPBOARD=1
after_mixed() { [ "$1" = firefox ] || clipboard_is 'Mixed|Text with a link in the block\.|A paragraph inside it\.|*'; }
# Buttons and links that hold only a picture of a font of icons: said by their titles.
web icons icons.html "500 700" 0.7
# Combo boxes and lists to choose from, in lines and in cells: what is chosen, never all they offer.
web choices choices.html "500 700" 0.7
# A page that puts itself together anew while Auri is in focus mode: what it holds now is read.
web loading loading.html "500 600" 0.8

# A page that is an application (role application, with regions of it that are documents).
# Two equal letters moved over in one quick run: Firefox reports them as one or as two, as it finds the time.
before_app() { [ "$1" != firefox ] || sed -i '/^cue  focus-mode/,/^say  "b"/{/^say  "a"$/{x;s/^/a/;/^aa/{x;d};x}}' e2e/results/firefox_app.transcript; }
web app webapp.html "500 700" 0.8

# The destination of a link (Auri+K): said once, shown in a window twice, copied from there.
before_link() { sed -i "s|file://$R/|file://REPO/|g" e2e/results/chromium_link.transcript; }
after_link() { clipboard_is "file://$R/e2e/fixtures/pages/article.html#modes|"; }
add chromium_link CLICK="500 600" KEY_DELAY=1.8 SHOW_CLIPBOARD=1 page chromium link article.html
# A PDF: read by line from page to page, its link and its pages found by their letters. What is said
# while it loads varies: compared from its first page.
before_pdf() { from_line chromium_pdf '^say  "Page 1, region'; }
add chromium_pdf KEY_DELAY=0.8 page chromium pdf document.pdf
# Controls in focus mode.
add chromium_widgets page chromium widgets widgets.html
# A profile for say all that announces no containers: in force from its first line, and left at its end.
chromium_say_all() {
  local c; c="$(config "$QUIET_TOML")"; mkdir -p "${c%/*}/profiles"
  printf '[presentation]\ncontext = false\n' > "${c%/*}/profiles/Say all.toml"; printf '[triggers]\nsayAll = "Say all"\n' > "${c%/*}/profile-triggers.toml"
  AURI_CONFIG="$c" chromium profiles_say_all profiles_say_all article.html && said profiles_say_all
}
add profiles_say_all CLICK="500 600" KEY_DELAY=0.7 chromium_say_all

# Tab through a form, and a browser that ran before Auri did: only what it says is compared.
tabs() { needs chromium && session e2e/harness/scenario_tab.sh "$1" "$2" "$3" -- "${@:4}" "file://$R/e2e/fixtures/pages/form.html" > "e2e/results/$1.out"; }
chromium_form() {
  AURI_CONFIG="$(config "$QUIET_TOML")" AURI_FIRST=1 PRE_KEYS="xdotool mousemove 500 600 click 1" tabs chromium 6 3 e2e/harness/browser.sh chromium --hide-procs && said chromium
}
add chromium APP_START_DELAY=8 chromium_form
chromium_started_first() { tabs chromium_started_first 2 0 e2e/harness/browser.sh chromium && golden chromium_started_first; }
add chromium_started_first APP_START_DELAY=8 chromium_started_first
firefox_tabs() { # name tabs back-tabs [VARIABLE=value...]
  docker image inspect "$FIREFOX_IMAGE" >/dev/null 2>&1 || { skip "$1: no image $FIREFOX_IMAGE"; return 1; }
  config "$QUIET_TOML" >/dev/null
  e2e/harness/firefox-container/run.sh "$@" "AURI_CONFIG=/work/e2e/results/$1.d/config.toml" 'PRE_KEYS=xdotool mousemove 500 600 click 1' > "e2e/results/$1.out" 2>&1
}
firefox_form() { firefox_tabs firefox 6 3 AURI_FIRST=1 && { from_line firefox '^say  "Auri Web Fixture, document"'; said firefox; }; }
GROUP=firefox add firefox firefox_form
firefox_started_first() {
  # Its accessibility comes up when its window is next used, and what is said first then varies.
  firefox_tabs firefox_started_first 3 0 || return
  check "a Firefox that ran before Auri is read without a restart" bash -c "grep -q 'Skip to content, link' $1 && grep -q '^say  \"About, link' $1"
}
GROUP=firefox add firefox_started_first firefox_started_first e2e/results/firefox_started_first.transcript
