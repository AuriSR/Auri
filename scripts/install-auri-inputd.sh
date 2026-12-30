#!/usr/bin/env bash
# Install or remove Auri's key helper, auri-inputd: what gives Auri its keys
# in a Wayland session (docs/developer/keyboard-input.md).
#
# The helper is a system service that runs as a user of its own, never as
# root. This script is what needs root, once: it puts the program, the
# service unit, the user and the policy in place, and starts the service.
#
#   sudo scripts/install-auri-inputd.sh              install and start
#   sudo scripts/install-auri-inputd.sh --update     replace the one installed; one that is turned off stays off
#   sudo scripts/install-auri-inputd.sh --uninstall  stop and remove
#
# Build first, as yourself:  cargo build --release -p auri-inputd
set -euo pipefail

HERE="$(cd "$(dirname "$0")/.." && pwd)"
FILES="$HERE/config/auri-inputd"
BINDIR="${BINDIR:-/usr/local/bin}"
PROGRAM="${PROGRAM:-$HERE/target/release/auri-inputd}"
UNIT=/etc/systemd/system/auri-inputd.service
SYSUSERS=/etc/sysusers.d/auri-inputd.conf
MODULES=/etc/modules-load.d/auri-inputd.conf
POLICY=/usr/share/polkit-1/actions/org.auri.inputd.policy
ACTION=org.auri.inputd.capture

# Up to version 1.3 the helper was let at /dev/uinput by an entry in the
# node's access list, which a rule of the device manager put there. Now the
# service makes a node of its own (see the unit).
drop_old_access() {
  rm -f /etc/udev/rules.d/60-auri-inputd.rules
  udevadm control --reload 2>/dev/null || true
  if command -v setfacl >/dev/null; then setfacl -x u:auri-inputd /dev/uinput 2>/dev/null || true; fi
}

[ "$(id -u)" = 0 ] || { echo "$0: run it as root (sudo $0)" >&2; exit 1; }

if [ "${1:-}" = "--uninstall" ]; then
  systemctl disable --now auri-inputd.service 2>/dev/null || true
  rm -f "$UNIT" "$SYSUSERS" "$MODULES" "$POLICY" "$BINDIR/auri-inputd" /dev/auri-uinput
  drop_old_access
  systemctl daemon-reload
  echo "auri-inputd is removed. Its user, auri-inputd, is left: remove it with 'userdel auri-inputd' if you wish."
  exit 0
fi

[ -x "$PROGRAM" ] || { echo "$0: $PROGRAM is not there. Build it first, as yourself: cargo build --release -p auri-inputd" >&2; exit 1; }
for tool in systemctl systemd-sysusers modprobe mknod; do
  command -v "$tool" >/dev/null || { echo "$0: $tool is needed and was not found" >&2; exit 1; }
done

RAN=true
if [ "${1:-}" = "--update" ] && ! systemctl is-active --quiet auri-inputd.service; then RAN=false; fi
# The program comes last, and only beside its place for now: one that is in
# its place says that the rest is there too, and a full disk leaves the old one.
trap 'rm -f "$BINDIR/auri-inputd.new"' EXIT
install -D -m 0755 "$PROGRAM" "$BINDIR/auri-inputd.new"
install -D -m 0644 "$FILES/auri-inputd.sysusers" "$SYSUSERS"
install -D -m 0644 "$FILES/auri-inputd.modules-load" "$MODULES"
install -D -m 0644 "$FILES/org.auri.inputd.policy" "$POLICY"
sed "s|@BINDIR@|$BINDIR|" "$FILES/auri-inputd.service" > "$UNIT"
chmod 0644 "$UNIT"

systemd-sysusers "$SYSUSERS"
# The running kernel may have no modules to load any more, after an update of
# it. What is installed then works once the computer was restarted.
LOADED=true
modprobe uinput || [ -e /sys/class/misc/uinput ] || LOADED=false
drop_old_access
systemctl daemon-reload
# The policy service sees a new file by itself; one that did not is told.
# Without the action the helper serves nobody.
if command -v pkaction >/dev/null && ! pkaction --action-id "$ACTION" >/dev/null 2>&1; then
  systemctl try-reload-or-restart polkit.service || true
fi
[ "${1:-}" = "--update" ] || systemctl enable auri-inputd.service
mv -f "$BINDIR/auri-inputd.new" "$BINDIR/auri-inputd"
if [ "$RAN" = false ]; then
  echo "auri-inputd is updated. It was not running, and is not started. To turn it on: sudo systemctl enable --now auri-inputd"
  exit 0
fi
if [ "$LOADED" = false ]; then
  echo "auri-inputd is installed, but the kernel could not load its module uinput, which the helper types with. After an update of the kernel that is so until the computer is restarted. Restart it: the helper starts with it."
  exit 0
fi
# Whether it started is asked below, and said.
systemctl restart auri-inputd.service || true
sleep 1
if systemctl is-active --quiet auri-inputd.service; then
  echo "auri-inputd is installed and running. Start Auri in your Wayland session: its commands work from then on."
  echo "If the keyboard ever stops answering: hold both Shift keys and press Escape. The helper lets go of every keyboard at once."
else
  echo "auri-inputd is installed but did not start. See: journalctl -u auri-inputd -e" >&2
  exit 1
fi
