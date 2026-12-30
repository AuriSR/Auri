#!/usr/bin/env bash
# An isolated Wayland session for Auri's end-to-end tests: a private session
# bus, private runtime and home directories, a private accessibility bus, a
# headless compositor (Mutter), and the test stand-in for Auri's key helper.
# Never touches the user's own session, screen reader, speech server, dconf,
# display or keyboards: no input device of the machine is opened.
#
# What is real here: the compositor, the toolkits under Wayland, the
# accessibility bus, Auri, its key helper backend, the helper's own logic
# (queueing, verdicts, the emergency chord). What is not: the helper's
# hold on the kernel's keyboards and its virtual keyboard. Keys are typed
# on the test helper's bench (type_keys.py), and what it would type on its
# virtual keyboard goes to the compositor through keys_to_compositor.py.
#
# usage: harness/wayland/session.sh -- command [args...]
# In the command's environment: AURI_E2E_BENCH is the bench socket.
set -euo pipefail
[ "${1:-}" = "--" ] && shift
HERE="$(cd "$(dirname "$0")" && pwd)"; REPO="$(cd "$HERE/../../.." && pwd)"
BENCH_BIN="${AURI_BENCH_BIN:-$REPO/target/release/auri-inputd-bench}"
[ -x "$BENCH_BIN" ] || { echo "$0: build first: cargo build --release (no $BENCH_BIN)" >&2; exit 2; }
command -v mutter >/dev/null || { echo "$0: mutter is needed for the headless Wayland session" >&2; exit 2; }
REAL_HOME="$HOME"
ROOT="$(mktemp -d /tmp/auri-e2e-wl.XXXXXX)"
mkdir -p "$ROOT/run" "$ROOT/home/.config" "$ROOT/home/.cache" "$ROOT/home/.local/share"
chmod 700 "$ROOT/run"
export AURI_E2E_ROOT="$ROOT" AURI_E2E_HARNESS="$HERE" AURI_E2E_BENCH_BIN="$BENCH_BIN"
export XDG_RUNTIME_DIR="$ROOT/run" HOME="$ROOT/home"
export XDG_CONFIG_HOME="$HOME/.config" XDG_CACHE_HOME="$HOME/.cache" XDG_DATA_HOME="$HOME/.local/share"
export XDG_STATE_HOME="$HOME/.local/state"
# This user was told how to take the keyboard back: Auri says it only the first time.
mkdir -p "$XDG_STATE_HOME/auri" && : > "$XDG_STATE_HOME/auri/keyboard-release-told"
export GSETTINGS_BACKEND=memory LC_ALL=C.UTF-8 LANG=C.UTF-8
export CARGO_HOME="${CARGO_HOME:-$REAL_HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$REAL_HOME/.rustup}"
unset DISPLAY WAYLAND_DISPLAY XAUTHORITY DBUS_SESSION_BUS_ADDRESS AT_SPI_BUS_ADDRESS \
      I3SOCK SWAYSOCK XDG_CURRENT_DESKTOP XDG_SESSION_TYPE PULSE_SERVER PIPEWIRE_RUNTIME_DIR \
      SPEECHD_ADDRESS GNOME_ACCESSIBILITY ACCESSIBILITY_ENABLED QT_ACCESSIBILITY \
      QT_LINUX_ACCESSIBILITY_ALWAYS_ON NO_AT_BRIDGE GTK_A11Y \
      AURI_CONTROL_SOCKET GDK_BACKEND QT_QPA_PLATFORM AURI_SESSION_TYPE AURI_INPUTD_SOCKET \
      BRLAPI_HOST BRLAPI_AUTH BRLAPI_KEYFILE WINDOWPATH XDG_VTNR \
      WINEPREFIX WINELOADER WINESERVER WINEDEBUG AURI_WINE_DIR AURI_WINE_INFO
# A test never takes the braille display BRLTTY drives here, nor serves the Wine prefixes in use here.
export AURI_BRAILLE=off AURI_WINE=off
export XDG_SESSION_TYPE=wayland XDG_CURRENT_DESKTOP=GNOME GTK_USE_PORTAL=0 GDK_DEBUG=no-portals
exec dbus-run-session -- "$HERE/inner.sh" "$@"
