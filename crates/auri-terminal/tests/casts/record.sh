#!/usr/bin/env bash
# Make the recordings again: each program is run for real in a terminal the
# recorder plays, with the keys of its `.steps` file. The programs that are
# not on the machine come from `e2e/harness/tui_apps.sh`.
# Each runs where it sees nothing of the machine: a user and a host of other
# names, no other processes, no network, a home of its own.
# usage: record.sh [name...]
set -euo pipefail
WORK=/tmp/auri
if [ "${AURI_RECORDING:-}" != inside ]; then
  HERE="$(cd "$(dirname "$0")" && pwd)"
  REPO="$(cd "$HERE/../../../.." && pwd)"
  AURI_TUI_ENV="$("$REPO/e2e/harness/tui_apps.sh")/tui_env.sh"
  export AURI_TUI_ENV
  REAL="$(mktemp -d)"
  trap 'rm -rf "$REAL"' EXIT
  printf 'tester:x:%s:%s:Tester:/tmp/auri/home:/bin/bash\n' "$(id -u)" "$(id -g)" > "$REAL/passwd"
  printf 'tester:x:%s:\n' "$(id -g)" > "$REAL/group"
  # The recorder and the recordings under names that say nothing of the machine: a
  # program that lists processes shows the recorder's command line.
  env AURI_RECORDING=inside bwrap --dev-bind / / --tmpfs /tmp --bind "$REAL" /tmp/auri --proc /proc \
    --ro-bind "$REPO/e2e/harness" /tmp/harness --ro-bind "$REPO/e2e/fixtures" /tmp/fixtures --bind "$HERE" /tmp/casts --chdir /tmp/casts \
    --unshare-pid --unshare-uts --unshare-net --hostname auri \
    --ro-bind "$REAL/passwd" /etc/passwd --ro-bind "$REAL/group" /etc/group /tmp/casts/record.sh "$@"
  exit
fi
. "$AURI_TUI_ENV"
HERE=/tmp/casts
RECORD=/tmp/harness/tui_record.py
export USER=tester LOGNAME=tester
export HOME="$WORK/home" XDG_CONFIG_HOME="$WORK/home/.config" XDG_CACHE_HOME="$WORK/home/.cache" XDG_STATE_HOME="$WORK/home/.state" XDG_DATA_HOME="$WORK/home/.data"
export LC_ALL=C.UTF-8 LANG=C.UTF-8 SHELL=/bin/bash EDITOR=nano
unset TMUX DISPLAY WAYLAND_DISPLAY
mkdir -p "$HOME" "$WORK/files/beta" "$WORK/files/gamma"
cd "$WORK/files"
printf 'first line\nsecond line here\nthird\n    indented four\nlast line\n' > alpha.txt
seq -f 'line %g' 1 120 > long.txt
printf '# Notes\n\nSome text.\n' > notes.md
printf 'inside beta\n' > beta/inner.txt
printf 'apple\nbanana\ncherry\nbeetroot\n' > fruit.txt
git init -q . && git -c user.name=Tester -c user.email=tester@example.org add -A >/dev/null && git -c user.name=Tester -c user.email=tester@example.org commit -qm 'first commit' && printf 'changed\n' >> alpha.txt
printf "PS1='\$ '\nunset HISTFILE PROMPT_COMMAND\n" > "$HOME/rc"
record() { # name size command...
  local name="$1" size="$2"; shift 2
  [ ${#WANTED[@]} -eq 0 ] || [[ " ${WANTED[*]} " == *" $name "* ]] || return 0
  echo "recording $name" >&2
  python3 "$RECORD" "$HERE/$name.cast" "$size" "$HERE/$name.steps" -- "$@"
}
WANTED=("$@")
record whiptail_checklist 80x24 whiptail --title Confirm --checklist "Pick fruit" 15 40 3 a Apple on b Banana off c Cherry off
record dialog_menu 80x24 dialog --title Settings --menu "Choose one" 15 40 4 1 Network 2 Display 3 Sound 4 Users
record dialog_form 80x24 dialog --title Account --inputbox "Your name:" 8 40
record dialog_radio 80x24 dialog --title Speed --radiolist "How fast" 12 40 3 s Slow off m Medium on f Fast off
record dialog_gauge 80x24 bash -c '(for p in 10 40 70 100; do echo $p; sleep 1.2; done) | dialog --title Copying --gauge "Copying files" 7 40 0'
record stream 80x24 python3 /tmp/fixtures/tui_stream.py
record ask 40x12 python3 /tmp/fixtures/tui_ask.py
record ask_cursor 40x12 python3 /tmp/fixtures/tui_ask.py cursor
record newt_networks 80x24 python3 /tmp/fixtures/tui_networks.py
record nano 80x24 nano -I
record less 80x24 less long.txt
record fzf 80x24 bash -c 'fzf < fruit.txt'
record vim 80x24 vim -u NONE -N alpha.txt
record nvim 80x24 nvim -u NONE alpha.txt
record htop 100x30 htop
record btop 100x30 btop
record lazygit 100x30 lazygit
record yazi 100x30 yazi
record ranger 100x30 ranger
record mc 100x30 mc -x
# A server of its own, stopped when the recording is over.
record tmux 100x30 tmux -S "$HOME/tmux.sock" -f /dev/null new-session bash --noprofile --rcfile "$HOME/rc"
tmux -S "$HOME/tmux.sock" kill-server 2>/dev/null || true
