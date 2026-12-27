# A Wayland session: Auri's keys through its key helper, in a headless compositor. What is real there
# and what is stood in for is told in e2e/harness/wayland/session.sh.

wayland() { # name steps application...
  needs mutter || return
  local b="${AURI%/*}/auri-inputd-bench"; [ -x "$b" ] || { bad "$1: build first: cargo build --release (no $b)"; return 1; }
  e2e/harness/wayland/session.sh -- e2e/harness/wayland/scenario_steps.sh "$1" "e2e/steps/$2.steps" -- "${@:3}" 2>&1 | grep -v "$FILTER" > "e2e/results/$1.out"
}
# The controls of a GTK 4 program, with the keys of the X11 scenario and every word of it.
wl_widgets() { wayland wl_gtk4_widgets gtk4_widgets python3 e2e/fixtures/gtk4_widgets.py && said wl_gtk4_widgets gtk4_widgets; }
add wl_gtk4_widgets wl_widgets
# Auri's commands on its own key, its menu as a window of the compositor, the emergency chord.
wl_keys() { wayland wl_keys_gtk4 wl_keys python3 e2e/fixtures/gtk4_form.py && said wl_keys_gtk4; }
add wl_keys_gtk4 KEY_DELAY=1.2 wl_keys
# Browse mode, whose plain keys the helper asks about.
wl_browse() {
  needs chromium || return
  AURI_CONFIG="$(config "$QUIET_TOML")" AURI_FIRST=1 wayland wl_chromium_browse web_browse e2e/harness/browser.sh chromium --hide-procs "file://$R/e2e/fixtures/pages/article.html" \
    && said wl_chromium_browse
}
add wl_chromium_browse APP_START_DELAY=8 KEY_DELAY=0.8 wl_browse
# Remote Access: controlled, the other computer's keys are typed on the helper's virtual keyboard, word for word
# as under X11; controlling, every key goes to the other computer. No grab ends as control comes back (the focus is
# not said again), and a chord's modifier is let go of last: goldens of its own.
wl_controlled() {
  needs openssl || return; link 47741 4721 slave
  AURI_ARGS="--remote-link-file $R/e2e/results/$CURRENT.link" wayland "$CURRENT" remote_controlled e2e/harness/remote_app.sh "$CURRENT" 47741 4721 9 9 45+84 || return
  said "$CURRENT" remote_controlled; golden "${CURRENT}_peer" remote_controlled_peer
}
add wl_remote_controlled APP_START_DELAY=4 SETTLE=7 KEY_DELAY=1.0 wl_controlled
wl_controlling() {
  needs openssl || return; link 47742 4722 master
  AURI_CONFIG="$(config $'[remote]\nenabled = true\nmute_on_local_control = true\n')" AURI_ARGS="--remote-link-file $R/e2e/results/$CURRENT.link" \
    wayland "$CURRENT" remote_controlling e2e/harness/remote_app.sh "$CURRENT" 47742 4722 "Recycle Bin, 1 of 5" "Start button" || return
  said "$CURRENT"; golden "${CURRENT}_peer"
}
add wl_remote_controlling APP_START_DELAY=4 AURI_START_DELAY=4 SETTLE=1 ROLE=slave KEY_DELAY=0.8 wl_controlling
