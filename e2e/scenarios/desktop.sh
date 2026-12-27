# Auri and the desktop: secure mode, the lock screen, notifications, being the desktop's screen reader,
# the control socket.

# Secure mode, as on the login screen: what NVDA blocks there is unavailable, and nothing is written.
secure_mode() {
  AURI_CONFIG="$(config "$(cat e2e/fixtures/secure_mode_config.toml; echo .)")"; sed -i '$d' "$AURI_CONFIG"; export AURI_CONFIG
  cp "$AURI_CONFIG" e2e/results/secure_mode.d/before.toml
  steps secure_mode secure_mode python3 e2e/fixtures/gtk3_form.py; said secure_mode
  check "the configuration is as it was" cmp "$AURI_CONFIG" e2e/results/secure_mode.d/before.toml
}
add secure_mode KEYMAP=speech_viewer_keymap AURI_ARGS=--secure KEY_DELAY=1.5 secure_mode

# Notifications with the popups of xfce4-notifyd. How long ago each came depends on timing.
notifications() {
  needs notify-send || return; [ -x /usr/lib/xfce4/notifyd/xfce4-notifyd ] || { skip "notifications: no xfce4-notifyd here"; return; }
  steps notifications notifications sh -c '/usr/lib/xfce4/notifyd/xfce4-notifyd & exec python3 e2e/fixtures/gtk3_form.py'
  sed -i -E 's/[0-9]+ seconds? ago/N seconds ago/' e2e/results/notifications.transcript; said notifications
}
add notifications KEY_DELAY=1.5 notifications

# A lock screen (a stand-in for MATE's): only its dialog is read and only NVDA's safe commands run while it
# is up. Then Auri started by systemd (a stand-in socket), by the session manager (a stand-in on the bus),
# and made MATE's screen reader (gsettings in a keyfile of the session's own).
cli() { session "e2e/harness/$2" "${@:3}" > "e2e/results/$1.transcript"; golden "$1"; }
add lock_screen_cli cli lock_screen_cli scenario_lock.sh
add desktop_cli cli desktop_cli scenario_desktop.sh

# The control socket through Auri's own subcommands, at each level of automation.
control() { # level
  local n="control_$1"
  session e2e/harness/scenario_control.sh "$1" > "e2e/results/${n}_cli.transcript"; golden "${n}_cli"
  case "$1" in
    control)
      check "the socket is its owner's only" grep -q "^socket mode 600, directory mode 700" e2e/results/control_control_cli.transcript
      check "commands are recorded by name, without what they gave" bash -c 'grep -q "command=read.focus" "$1" && ! grep -q "Ada Lovelace" "$1"' _ e2e/results/control_control.log;;
    off)
      only control_off say; golden control_off
      check "reading output, waiting and commands that read the screen are refused" [ "$(grep -c '^exit 9' e2e/results/control_off_cli.transcript)" = 6 ];;
  esac
}
for level in control observe off; do add "control_$level" control "$level"; done
