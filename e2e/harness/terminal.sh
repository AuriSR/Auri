#!/usr/bin/env bash
# Launch a terminal emulator inside the isolated session with a shell whose
# prompt, history and start-up files are the same on every machine.
# usage: terminal.sh <lxterminal|ghostty>
# TITLES=1: the shell writes the running command into the title of the window, and
# the folder while it waits, as the shell integration of terminals does.
[ -n "${AURI_E2E_ROOT:-}" ] || { echo "not isolated" >&2; exit 97; }
# A start-up file of its own: the prompt is "$ " whatever the machine, and no history is kept.
printf '%s\n' "PS1='\$ '" 'unset HISTFILE PROMPT_COMMAND' '. ~/progress.sh' > "$HOME/terminal-rc"
title=(--title=Terminal)
if [ -n "${TITLES:-}" ]; then
  title=()
  printf '%s\n' "PROMPT_COMMAND='printf \"\\e]2;folder\\a\"'" "trap 'printf \"\\e]2;%s\\a\" \"\$BASH_COMMAND\"' DEBUG" >> "$HOME/terminal-rc"
fi
# What the scenario of table mode writes with cat, and what that of progress runs.
cp "$(dirname "$0")"/../fixtures/tables/* "$(dirname "$0")/../fixtures/progress.sh" "$HOME/"
cd "$HOME" || exit 97
# No key bindings of the machine either.
export INPUTRC=/dev/null
export TERM=xterm-256color
case "$1" in
  lxterminal) exec lxterminal "${title[@]}" -e "bash --noprofile --rcfile $HOME/terminal-rc" ;;
  ghostty) exec ghostty "${title[@]}" --shell-integration=none -e bash --noprofile --rcfile "$HOME/terminal-rc" ;;
  *) echo "unknown terminal: $1" >&2; exit 2 ;;
esac
