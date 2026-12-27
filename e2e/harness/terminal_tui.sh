#!/usr/bin/env bash
# Launch a terminal emulator inside the isolated session with one program
# ready to start: typing `go` and Enter starts it. The programs that are not on the machine come from
# e2e/harness/tui_apps.sh (AURI_E2E_TUI_ENV names its tui_env.sh).
# usage: terminal_tui.sh <lxterminal|ghostty> <program>
[ -n "${AURI_E2E_ROOT:-}" ] || { echo "not isolated" >&2; exit 97; }
E="$(cd "$(dirname "$0")/.." && pwd)"
cd "$HOME" || exit 97
[ -z "${AURI_E2E_TUI_ENV:-}" ] || . "$AURI_E2E_TUI_ENV"
# The same files for every program, in a repository for those that read one.
F="$HOME/files"; mkdir -p "$F/beta" "$F/gamma"
printf 'first line\nsecond line here\nthird\n    indented four\nlast line\n' > "$F/alpha.txt"
printf 'apple\nbanana\ncherry\nbeetroot\n' > "$F/fruit.txt"
printf '# Notes\n\nSome text.\n' > "$F/notes.md"
for n in $(seq 1 400); do echo "line $n"; done > "$F/lines.txt"
printf 'inside\n' > "$F/beta/inner.txt"
# One commit, of the same name on every run: its date is given.
(cd "$F" && export GIT_AUTHOR_DATE='2024-01-02T03:04:05Z' GIT_COMMITTER_DATE='2024-01-02T03:04:05Z' GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null \
  && git init -q -b main . 2>/dev/null && git -c user.name=Tester -c user.email=tester@example.invalid add -A >/dev/null 2>&1 \
  && git -c user.name=Tester -c user.email=tester@example.invalid commit -qm 'first commit' >/dev/null 2>&1; printf 'changed\n' >> alpha.txt) || true
# Programs that show who the user is, the machine's name, where the files are
# or what else runs are given other names, one place and nothing else running.
printf 'tester:x:%s:%s:Tester:%s:/bin/bash\n' "$(id -u)" "$(id -g)" "$HOME" > "$HOME/passwd"
NEUTRAL="bwrap --dev-bind / / --unshare-uts --hostname auri --unshare-pid --proc /proc --ro-bind $HOME/passwd /etc/passwd --tmpfs /mnt --bind $F /mnt/files --chdir /mnt/files"
case "$2" in
  whiptail) GO='whiptail --title Confirm --checklist "Pick fruit" 15 40 3 a Apple on b Banana off c Cherry off' ;;
  dialog|tabs) GO='dialog --title Settings --menu "Choose one" 15 40 4 1 Network 2 Display 3 Sound 4 Users 2>"$HOME/answer"; cat "$HOME/answer"; echo' ;;
  dialog_form) GO='dialog --title Account --inputbox "Your name:" 8 40 2>"$HOME/answer"; cat "$HOME/answer"; echo' ;;
  dialog_radio) GO='dialog --title Speed --radiolist "How fast" 12 40 3 s Slow off m Medium on f Fast off 2>"$HOME/answer"; cat "$HOME/answer"; echo' ;;
  dialog_yesno) GO='dialog --title Sure --yesno "Delete the file?" 7 40' ;;
  dialog_gauge) GO='(for p in 10 40 70 100; do echo $p; sleep 1.2; done) | dialog --title Copying --gauge "Copying files" 7 40 0' ;;
  stream) GO="python3 $E/fixtures/tui_stream.py" ;;
  ask) GO="python3 $E/fixtures/tui_ask.py" ;;
  networks) GO="python3 $E/fixtures/tui_networks.py" ;;
  nano) GO='nano --ignorercfiles alpha.txt' ;;
  vim) GO='vim -u NONE -i NONE -n alpha.txt' ;;
  nvim) GO='nvim -u NONE -i NONE -n alpha.txt' ;;
  less) GO='less lines.txt' ;;
  fzf) GO='fzf --no-color < fruit.txt' ;;
  # Its panels with the names alone: the sizes and the times are not the same on every machine.
  mc) mkdir -p "${XDG_CONFIG_HOME:-$HOME/.config}/mc"
    printf '[New Left Panel]\nlist_format=user\nuser_format=half type name\n[New Right Panel]\nlist_format=user\nuser_format=half type name\n' > "${XDG_CONFIG_HOME:-$HOME/.config}/mc/panels.ini"
    GO="$NEUTRAL mc --nosubshell" ;;
  htop) GO="$NEUTRAL htop" ;;
  btop) GO="$NEUTRAL btop" ;;
  # It asks the network for a newer version of itself, and says so when there is one.
  lazygit) mkdir -p "${XDG_CONFIG_HOME:-$HOME/.config}/lazygit"; printf 'update:\n  method: never\n' > "${XDG_CONFIG_HOME:-$HOME/.config}/lazygit/config.yml"
    GO="$NEUTRAL lazygit" ;;
  yazi) GO="$NEUTRAL yazi" ;;
  ranger) GO="$NEUTRAL ranger" ;;
  # A server of its own, never the user's; its shells as the terminal's, and no clock or machine's name in its line.
  tmux) printf '%s\n' "set -g default-command 'bash --noprofile --rcfile $HOME/terminal-rc'" 'set -g status-left "[tmux] "' 'set -g status-right ""' \
      'set -g set-titles off' 'set -g automatic-rename off' > "$HOME/tmux.conf"
    GO="tmux -S $HOME/tmux.sock -f $HOME/tmux.conf new-session" ;;
  *) GO="$2" ;;
esac
# A start-up file of its own: the prompt is "$ " whatever the machine, and no history is kept.
{ printf '%s\n' "PS1='\$ '" 'unset HISTFILE PROMPT_COMMAND' "cd '$F'"; printf 'go() { %s; }\n' "$GO"; } > "$HOME/terminal-rc"
# The shell of a second tab is the user's own kind: the same prompt there, and no title that names anyone.
for f in .bashrc .bash_profile; do printf '%s\n' "PS1='\$ '" 'unset HISTFILE PROMPT_COMMAND' > "$HOME/$f"; done
export INPUTRC=/dev/null TERM=xterm-256color EDITOR=nano
case "$1" in
  lxterminal) exec lxterminal --title=Terminal -e "bash --noprofile --rcfile $HOME/terminal-rc" ;;
  ghostty) exec ghostty --title=Terminal --shell-integration=none -e bash --noprofile --rcfile "$HOME/terminal-rc" ;;
  *) echo "unknown terminal: $1" >&2; exit 2 ;;
esac
