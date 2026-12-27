# Remote Access, NVDA's protocol, with a peer that plays the server and the other computer
# (e2e/harness/remote_peer.py). What the peer got is compared too.

link() { printf 'nvdaremote://127.0.0.1:%s?key=%s&mode=%s&insecure=true\n' "$1" "$2" "$3" > "e2e/results/$CURRENT.link"; } # port key mode
remote() { # steps port key what the peer sends...
  steps "$CURRENT" "$1" e2e/harness/remote_app.sh "$CURRENT" "${@:2}"
}
linked() { AURI_ARGS="--remote-link-file $R/e2e/results/$CURRENT.link" remote "$@"; }

# Controlled: the keys of the controlling NVDA move the focus and run Auri's commands, and what Auri says goes to it.
remote_controlled() {
  needs openssl || return; link 47731 4711 slave
  linked remote_controlled 47731 4711 9 9 45+84; said remote_controlled; golden remote_controlled_peer
}
add remote_controlled APP_START_DELAY=4 SETTLE=7 KEY_DELAY=1.0 remote_controlled
# Braille shared with a peer of 10 cells: Auri writes for it, and runs the key of its display.
remote_braille() {
  needs openssl || return; link 47737 4717 slave
  linked remote_braille 47737 4717 br:braille_scrollForward 9; said remote_braille; golden remote_braille_peer; golden remote_braille_cells
}
add remote_braille APP_START_DELAY=4 SETTLE=7 KEY_DELAY=1.0 PEER_BRAILLE=10 remote_braille
# Controlling, muted while the local computer is: what the other says is said here, and the keys go there.
remote_controlling() {
  needs openssl || return; link 47732 4712 master
  AURI_CONFIG="$(config $'[remote]\nenabled = true\nmute_on_local_control = true\n')" linked remote_controlling 47732 4712 "Recycle Bin, 1 of 5" "Start button"
  said remote_controlling; golden remote_controlling_peer
}
add remote_controlling APP_START_DELAY=4 AURI_START_DELAY=4 SETTLE=1 ROLE=slave KEY_DELAY=0.8 remote_controlling
# The Connect dialog to a server whose certificate nobody signed: trusted, joined.
remote_dialog() {
  needs openssl || return
  AURI_CONFIG="$(config $'[remote]\nenabled = true\n')" remote remote_dialog 47733 4713 9
  sed -i -E 's/fingerprint: [0-9a-f]{64}/fingerprint: FINGERPRINT/' e2e/results/remote_dialog.transcript; said remote_dialog; golden remote_dialog_peer
}
add remote_dialog APP_START_DELAY=4 SETTLE=6 KEY_DELAY=0.5 remote_dialog
# Disconnecting a controlled computer asks first: No, then Yes.
remote_disconnect() {
  needs openssl || return; link 47736 4716 slave
  linked remote_disconnect 47736 4716; said remote_disconnect; golden remote_disconnect_peer
}
add remote_disconnect APP_START_DELAY=4 KEY_DELAY=1.0 SETTLE=2 remote_disconnect
