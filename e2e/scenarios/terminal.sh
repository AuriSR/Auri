# Terminals. LXTerminal (VTE) tells of its changes; Ghostty tells nothing, and what it shows is
# looked at by the clock. What does not depend on that runs in LXTerminal only, and so do the programs
# that draw the screen themselves (the group's names with tui_): recordings of the same programs are
# narrated by the tests of auri-terminal, in both ways.

terminal() { # name steps terminal
  needs "$3" || return
  steps "$1" "$2" e2e/harness/terminal.sh "$3" && said "$1"
}
both() { # name [VARIABLE=value...] command...: <name>_lxterminal and <name>_ghostty
  local t v=(); local n="$1"; shift
  while [[ "$1" =~ ^[A-Z_][A-Z_0-9]*= ]]; do v+=("$1"); shift; done
  for t in lxterminal ghostty; do add "${n}_$t" APP_START_DELAY=5 SETTLE=1 "${v[@]}" "$1" "${n}_$t" "${@:2}" "$t"; done
}

# What is typed is echoed, what a command writes is said after Enter, the arrow keys say where the
# caret comes to; a password is not echoed.
both terminal KEY_DELAY=0.5 terminal terminal
# After Enter only what the command writes is said, not the command, which the shell puts into the title
# of the window and draws anew after a search of the history. Figures alone are output.
silent_echo() { AURI_CONFIG="$(config $'[keyboard]\necho = "none"\n')" terminal "$@"; }
both terminal_command TITLES=1 KEY_DELAY=0.4 silent_echo terminal_command
# Keys pressed almost at once, with no echo of them: see typed_fast_gtk3.
both typed_fast THEN_ENTER=1 PRE_KEYS="$R/e2e/harness/type_fast.sh" silent_echo typed_fast
# The Auri Cursor on the keypad, by line, word and character while a command is still writing (which is
# not said meanwhile), the keypad typing its digits with Num Lock on.
both review KEY_DELAY=0.3 PRE_KEYS="xdotool type --delay 60 \"printf 'one\\ntwo words\\n'; sleep 5; echo late\"; xdotool key Return; sleep 0.8" \
  terminal review_terminal
# Table mode: the table keys in what a command wrote, and the Auri Cursor with them.
both terminal_tables KEY_DELAY=0.3 terminal terminal_tables
add terminal_tables_kinds_lxterminal APP_START_DELAY=5 SETTLE=1 KEY_DELAY=0.3 terminal terminal_tables_kinds_lxterminal terminal_tables_kinds lxterminal
# Lines a command writes over and over: a bar is reported as the setting for progress bars says, what is
# written above it is said, a mark that turns is not.
both terminal_progress KEY_DELAY=0.3 terminal terminal_progress
progress_beeps() {
  local n=terminal_progress_beep_lxterminal; needs lxterminal || return
  AURI_CONFIG="$(config $'[presentation]\nprogress_bar_output = "beep"\n')" steps $n terminal_progress e2e/harness/terminal.sh lxterminal
  check "the bars beep" [ "$(grep -c '^cue  beep' e2e/results/$n.transcript)" -ge 6 ]
  check "and say nothing" bash -c "! grep -q percent e2e/results/$n.transcript"
}
add terminal_progress_beep_lxterminal APP_START_DELAY=5 SETTLE=1 KEY_DELAY=0.3 progress_beeps
# What the user asked not to hear: silence until the prompt or a question, and lines that change without a word.
for s in quiet region; do add "terminal_${s}_lxterminal" APP_START_DELAY=5 SETTLE=1 KEY_DELAY=0.3 terminal "terminal_${s}_lxterminal" "terminal_$s" lxterminal; done
# What the Auri Cursor read last is copied, and the next line added to it.
review_copy() { needs lxterminal || return; steps "$CURRENT" review_copy e2e/harness/terminal.sh lxterminal; clipboard_is 'two words|one|'; }
add review_copy_lxterminal APP_START_DELAY=5 SETTLE=1 SHOW_CLIPBOARD=1 \
  PRE_KEYS="xdotool type --delay 60 \"printf 'one\\ntwo words\\n'\"; xdotool key Return; sleep 0.8" review_copy
# Line indentation in an editor (nano 6 or later: its option --zero hides its bars).
indentation() {
  nano --help 2>/dev/null | grep -q -e '--zero' || { skip "$CURRENT: no nano 6 here"; return; }
  AURI_CONFIG="$(config $'[keyboard]\necho = "none"\n[formatting]\nline_indentation = "speech"\n')" terminal "$CURRENT" terminal_indentation lxterminal
}
add terminal_indentation_lxterminal APP_START_DELAY=5 SETTLE=1 \
  PRE_KEYS="xdotool type --delay 60 \"printf '    four\\n\\t\\ttwo\\nend\\n' > f; nano -I -0 f\"; xdotool key Return; sleep 1.5" indentation

# Programs that draw the screen themselves: dialogs, editors and a pager by where the cursor comes, file
# managers and menus by where the bar is, panes, a program that answers word by word, a box with a cursor
# the program draws. What is not on the machine is fetched once (e2e/harness/tui_apps.sh); what shows who
# the user is runs under another name (bwrap).
tui_programs() { TUI_ENV="$(e2e/harness/tui_apps.sh 2>/dev/null)/tui_env.sh"; [ -f "$TUI_ENV" ] || TUI_ENV=; }
tui() { # program terminal
  local program="$1"
  case "$1" in dialog_*|tabs) program=dialog;; stream|ask) program=python3;; networks) program=python3; python3 -c "import snack" 2>/dev/null || program=newt;;
    mc|ranger|yazi|lazygit|htop|btop) needs bwrap || return;; esac
  needs "$2" || return
  tui_programs
  # shellcheck disable=SC1090 # made by tui_apps.sh
  ( [ -z "$TUI_ENV" ] || . "$TUI_ENV"; have "$program" ) || { skip "$CURRENT: no $program here"; return 1; }
  AURI_E2E_TUI_ENV="$TUI_ENV" steps "$CURRENT" "tui_$1" e2e/harness/terminal_tui.sh "$2" "$1"
}
tui_said() { tui "$@" && said "$CURRENT"; }
for a in whiptail dialog dialog_radio dialog_form dialog_gauge networks nano vim less fzf tmux stream ask mc ranger yazi lazygit htop btop; do
  add "tui_${a}_lxterminal" APP_START_DELAY=5 KEY_DELAY=0.6 SETTLE=1 tui_said "$a" lxterminal
done
for a in dialog ask tmux; do add "tui_${a}_ghostty" APP_START_DELAY=5 KEY_DELAY=0.6 SETTLE=1 tui_said "$a" ghostty; done
# Two tabs of one window: what is in front is told for the tab the user is in, also after coming back to one.
tabs_told() { # transcript
  case "$(sed -n 's/^say  //p' "$1" | tr '\n' ' ')" in
    *'"2 Display, 2 of 4"'*'"hi $"'*'"Settings, dialog. Choose one, OK, button" "3 Sound, 3 of 4"'*'"ho $"'*) ;; *) return 1;; esac
}
tui_tabs() { tui tabs "$1" && check "a dialog in one tab, a shell in the other" tabs_told "e2e/results/$CURRENT.transcript"; }
for t in lxterminal ghostty; do add "tui_tabs_$t" APP_START_DELAY=5 KEY_DELAY=0.6 SETTLE=1 tui_tabs "$t"; done
