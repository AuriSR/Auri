#!/usr/bin/env bash
# Launch Pluma inside the isolated session on a file in a home whose folders,
# files and dates are the same on every machine, for its Open dialog to list.
[ -n "${AURI_E2E_ROOT:-}" ] || { echo "not isolated" >&2; exit 97; }
cd "$HOME" || exit 97
mkdir -p Desktop Documents Music
for i in $(seq 1 30); do printf '%s\n' "$i" > "file$i.txt"; done
# After "hello": NVDA's own text of its line indentation test, then lines indented by
# 4 spaces, by 2 tabs and not at all (e2e/steps/pluma_indentation.steps).
printf 'hello\ndef foo\n\thello\n\n\tworld\n\ndef bar\n\n    four\n\t\ttwo\nend\n' > notes.txt
touch -d '2020-01-02 03:04' Desktop Documents Music ./*.txt
# PLUMA_AUTO_INDENT=1: Preferences, Editor, "Enable automatic indentation" on. The session keeps
# settings in memory; this one is read from a key file in its home, by Pluma alone.
if [ "${PLUMA_AUTO_INDENT:-0}" = 1 ]; then
  mkdir -p "$XDG_CONFIG_HOME/glib-2.0/settings"
  printf '[org/mate/pluma]\nauto-indent=true\n' > "$XDG_CONFIG_HOME/glib-2.0/settings/keyfile"
  export GSETTINGS_BACKEND=keyfile
fi
# Pluma runs once for a user: a second one hands its file over to the first, through a socket in the
# directory for temporary files, and ends. That may be another scenario's, or the user's own.
export TMPDIR="$XDG_RUNTIME_DIR"
exec pluma notes.txt
