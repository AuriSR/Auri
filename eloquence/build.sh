#!/usr/bin/env bash
# Builds what Auri's Eloquence speaks with, its languages, into target/eloquence:
#   LANGUAGE.evl, a pack for each of the eleven languages
#   klatt.tables, the tables of the synthesizer
# The engine is Auri's (crates/auri-eloquence-engine). The languages are made
# from the source of OpenEVV (https://github.com/Mudb0y/openevv) and what
# is changed in it here (packs.py). They hold data of IBM and ETI, which is why
# they are in no commit of Auri: this fetches the source.
#
#   eloquence/build.sh [--sums] [FOLDER]
#
# FOLDER is where they go instead; Auri also looks in ~/.local/share/auri/eloquence.
# --sums writes SHA256SUMS anew, after a change to the files here. Without it, what
# was made has to be what the sums say: the same as was listened to.
# OPENEVV names a clone that is there already. Needs git, Python 3.12 and a C compiler.
set -euo pipefail
E="$(cd "$(dirname "$0")" && pwd)"; TARGET="${CARGO_TARGET_DIR:-$E/../target}"
SUMS=0; if [ "${1:-}" = --sums ]; then SUMS=1; shift; fi
OUT="${1:-$TARGET/eloquence}"; mkdir -p "$OUT" "$TARGET"; OUT="$(cd "$OUT" && pwd)"
for program in git python3 "${CC:-cc}"; do
  command -v "${program%% *}" > /dev/null || { echo "$0: $program is not installed" >&2; exit 2; }
done
WORK="$(mktemp -d "$TARGET/eloquence-work.XXXXXX")"; trap 'rm -rf "$WORK"' EXIT

SOURCE="${OPENEVV:-$TARGET/openevv}"
mapfile -t commits < <(sed -n 's/^\(BASE\|LATER\) = "\([0-9a-f]\{40\}\)"$/\2/p' "$E/packs.py")
[ ${#commits[@]} = 2 ] || { echo "$0: packs.py names no commits" >&2; exit 1; }
[ -d "$SOURCE" ] || git init --quiet --bare "$SOURCE"
for commit in "${commits[@]}"; do
  git -C "$SOURCE" cat-file -e "$commit^{commit}" 2> /dev/null || git -C "$SOURCE" fetch --quiet --depth 1 https://github.com/Mudb0y/openevv.git "$commit"
done

python3 -I "$E/packs.py" "$SOURCE" "$WORK" "$WORK/out"
if [ "$SUMS" = 1 ]; then (cd "$WORK/out" && sha256sum -- * > "$E/SHA256SUMS")
else (cd "$WORK/out" && sha256sum --check --strict --quiet "$E/SHA256SUMS") || { echo "$0: what was made is not what $E/SHA256SUMS says" >&2; exit 1; }; fi
for file in "$WORK"/out/*; do install -m644 "$file" "$OUT/.new" && mv -f "$OUT/.new" "$OUT/${file##*/}"; done
echo "$OUT"
