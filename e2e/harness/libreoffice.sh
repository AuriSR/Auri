#!/usr/bin/env bash
# Launch LibreOffice inside the isolated session on one of the fixture documents, with a
# private profile made fresh from the seed in e2e/fixtures/libreoffice/: no first-start
# dialog, no recovery, spell checking with a tiny en_US dictionary of the documents' words
# (all but "helo" and "wrold"), the GTK 3 toolkit whose accessibility Auri reads.
# usage: libreoffice.sh <writer|browse|chapters|tables|calc|impress>
[ -n "${AURI_E2E_ROOT:-}" ] || { echo "not isolated" >&2; exit 97; }
F="$(cd "$(dirname "$0")/../fixtures/libreoffice" && pwd)"
case "${1:-}" in
  writer) DOC=writer.fodt ;;
  browse) DOC=browse.fodt ;;
  chapters) DOC=chapters.fodt ;;
  tables) DOC=tables.fodt ;;
  calc) DOC=calc.fods ;;
  impress) DOC=impress.fodp ;;
  *) echo "usage: $0 <writer|browse|chapters|tables|calc|impress>" >&2; exit 2 ;;
esac
# Only ever the session's own home, made for it: what is removed below is its own.
case "$HOME" in "$AURI_E2E_ROOT"/*) ;; *) echo "home is not the session's" >&2; exit 97 ;; esac
cd "$HOME" || exit 97
# A lock file left by an earlier start would bring up "document in use".
rm -rf lo-profile lo-dict; rm -f ./.~lock.*
mkdir -p lo-profile/user lo-dict
cp "$F/en_US.aff" "$F/en_US.dic" lo-dict/
sed "s|@DICT@|file://$HOME/lo-dict|g" "$F/registrymodifications.xcu" > lo-profile/user/registrymodifications.xcu
cp "$F/$DOC" "$DOC"
export SAL_USE_VCLPLUGIN=gtk3
exec soffice -env:UserInstallation="file://$HOME/lo-profile" --norestore --nologo --nodefault "$DOC"
