#!/usr/bin/env bash
# Isolated test session for Auri Auri end-to-end tests.
# Private D-Bus session bus, private runtime/home dirs, Xvfb display, private
# accessibility bus, optional window manager. Never touches the user's own
# session, screen reader, speech server, dconf or display.
#
# usage: harness/session.sh [--no-a11y] [--wm] -- command [args...]
set -euo pipefail
A11Y=1; WM=0
while [ $# -gt 0 ]; do case "$1" in
  --no-a11y) A11Y=0; shift;; --wm) WM=1; shift;; --) shift; break;; *) break;; esac; done
HERE="$(cd "$(dirname "$0")" && pwd)"
REAL_HOME="$HOME"
ROOT="$(mktemp -d /tmp/auri-e2e.XXXXXX)"
mkdir -p "$ROOT/run" "$ROOT/home/.config" "$ROOT/home/.cache" "$ROOT/home/.local/share"
chmod 700 "$ROOT/run"
export AURI_E2E_ROOT="$ROOT" AURI_E2E_A11Y="$A11Y" AURI_E2E_WM="$WM" AURI_E2E_HARNESS="$HERE"
export XDG_RUNTIME_DIR="$ROOT/run" HOME="$ROOT/home"
export XDG_CONFIG_HOME="$HOME/.config" XDG_CACHE_HOME="$HOME/.cache" XDG_DATA_HOME="$HOME/.local/share" XDG_STATE_HOME="$HOME/.local/state"
export GSETTINGS_BACKEND=memory LC_ALL=C.UTF-8 LANG=C.UTF-8
# What Auri's own eSpeak NG says goes into a file, never to the audio output.
export AURI_ESPEAK_OUTPUT="$ROOT/espeak-sound.raw"
# Eloquence is offered only in the scenario that names its library, wherever else it is installed.
export AURI_ELOQUENCE_LIBRARY="${AURI_E2E_ELOQUENCE:-/nonexistent/libeci.so.1}"
export CARGO_HOME="${CARGO_HOME:-$REAL_HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$REAL_HOME/.rustup}"
unset DISPLAY WAYLAND_DISPLAY XAUTHORITY DBUS_SESSION_BUS_ADDRESS AT_SPI_BUS_ADDRESS \
      I3SOCK SWAYSOCK XDG_CURRENT_DESKTOP XDG_SESSION_TYPE PULSE_SERVER PIPEWIRE_RUNTIME_DIR \
      SPEECHD_ADDRESS GNOME_ACCESSIBILITY ACCESSIBILITY_ENABLED QT_ACCESSIBILITY \
      QT_LINUX_ACCESSIBILITY_ALWAYS_ON NO_AT_BRIDGE GTK_A11Y \
      AURI_CONTROL_SOCKET GDK_BACKEND QT_QPA_PLATFORM \
      BRLAPI_HOST BRLAPI_AUTH BRLAPI_KEYFILE WINDOWPATH XDG_VTNR \
      WINEPREFIX WINELOADER WINESERVER WINEDEBUG AURI_WINE_DIR AURI_WINE_INFO \
      JAVA_TOOL_OPTIONS JDK_JAVA_OPTIONS _JAVA_OPTIONS AURI_JAVA_INFO AURI_JAVA_AGENT
# A test never takes the braille display BRLTTY drives here: a braille
# scenario gives its own stand-in display. Nor does it serve the Wine
# prefixes in use here: the Wine scenario serves its own. Nor does it read
# Java programs: the Java scenarios do (and only those of their own session).
export AURI_BRAILLE=off AURI_WINE=off AURI_JAVA=off
export XDG_SESSION_TYPE=x11 GTK_USE_PORTAL=0 GDK_DEBUG=no-portals
# Applications that draw with OpenGL have no graphics card here: Mesa draws for them, with a
# thread for each of the processor's unless it is told otherwise.
export LP_NUM_THREADS=1
exec dbus-run-session -- "$HERE/inner.sh" "$@"
