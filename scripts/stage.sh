#!/usr/bin/env bash
# Put Auri's files where an installation keeps them, from a release build:
# the one layout a distribution's package and the user's own installation
# share. Builds nothing: build first (cargo build --release, for Eloquence
# eloquence/build.sh, for Wine wine/build.sh, for Java programs java/build.sh).
#
#   scripts/stage.sh DESTDIR PREFIX [auri|inputd|all]   (auri when not said)
#
#   PREFIX/bin/auri, PREFIX/bin/auri-ui
#   PREFIX/lib/auri/auri-espeak-voice                 (eSpeak NG's library speaking, with marks; when it was built)
#   PREFIX/lib/auri/auri-eloquence-voice              (Eloquence speaking; when it was built)
#   PREFIX/lib/auri/eloquence/*.evl, klatt.tables     (its languages; when they were built)
#   PREFIX/lib/auri/wine/auri-wine-host{64,32}.exe   (when they were built)
#   PREFIX/lib/auri/wine/auri-wine-hook{64,32}.dll   (the library each loads into programs)
#   PREFIX/lib/auri/wine/nvdaControllerClient{64,32}.dll (for programs written for NVDA that bring none)
#   PREFIX/lib/auri/java/auri-java.jar                (Auri's agent for Java programs; when it was built)
#   PREFIX/lib/auri/java/libauri-java.so              (what loads it into Java runtimes without the part for agents)
#   PREFIX/lib/auri/installed-as                      (how it was installed, when AURI_INSTALLED_AS says so)
#   PREFIX/share/applications/auri.desktop
#   PREFIX/share/applications/auri-addon.desktop      (an add-on package opened in the file manager: `auri addon open`)
#   PREFIX/share/mime/packages/auri-addon.xml         (what kind of file an add-on package is)
#   PREFIX/lib/systemd/user/auri.service              (or UNITDIR)
#   PREFIX/share/licenses/auri/LICENSE                 (or LICENSEDIR)
#   PREFIX/share/licenses/auri/LICENSE-OpenEVV         (that of the source Eloquence's engine is a translation of)
# and inputd: auri-inputd and what it needs as a system service (it stays
# off until enabled). In a release archive the programs are beside this
# folder, in a checkout in its target directory; AURI_BUILD,
# ELOQUENCE_BUILD, WINE_BUILD and JAVA_BUILD name another place. AURI_INSTALLED_AS is installer, deb, rpm or
# arch: Auri then updates itself from its releases, in that way. Without it
# Auri does not update itself.
set -euo pipefail
[ $# -ge 2 ] || { echo "usage: $0 DESTDIR PREFIX [auri|inputd|all]" >&2; exit 2; }
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DEST="$1"; PREFIX="$2"; WHAT="${3:-auri}"
if [ -x "$ROOT/bin/auri" ]; then BUILT="$ROOT/bin"; PARTS="$ROOT"; else BUILT="${CARGO_TARGET_DIR:-$ROOT/target}/release"; PARTS="$ROOT/target"; fi
TARGET="${AURI_BUILD:-$BUILT}"
ELOQUENCE="${ELOQUENCE_BUILD:-$PARTS/eloquence}"
WINE="${WINE_BUILD:-$PARTS/wine}"
JAVA="${JAVA_BUILD:-$PARTS/java}"
UNITDIR="${UNITDIR:-$PREFIX/lib/systemd/user}"
LICENSEDIR="${LICENSEDIR:-$PREFIX/share/licenses/auri}"
case "$WHAT" in auri|inputd|all) ;; *) echo "$0: $WHAT is none of auri, inputd, all" >&2; exit 2;; esac
# The prefix goes into a desktop entry and service units as it is.
case "$PREFIX" in /*) ;; *) echo "$0: PREFIX must be an absolute path" >&2; exit 2;; esac
case "$PREFIX$UNITDIR" in *[!A-Za-z0-9._/+@-]*) echo "$0: $PREFIX: only letters, digits and ._/+@- can be in the path" >&2; exit 2;; esac
# Every file is written beside its place, and they take their places together once all are there: a full disk or
# a computer that goes off must not leave half a screen reader where a whole one was.
PUT=()
put() { PUT+=("$3"); install -Dm"$1" "$2" "$3.new"; } # mode, source, place
filled() { PUT+=("$2"); sed "s|@BINDIR@|$PREFIX/bin|g" "$1" | install -Dm644 /dev/stdin "$2.new"; } # source, place
trap 'for file in "${PUT[@]}"; do rm -f "$file.new"; done' EXIT
if [ "$WHAT" != inputd ]; then
for program in auri-ui auri; do
  [ -x "$TARGET/$program" ] || { echo "$0: $TARGET/$program is not built" >&2; exit 1; }
done
# Auri finds its program for eSpeak NG's library in ../lib/auri beside its own (without it, eSpeak NG's own
# program speaks, which tells no marks).
if [ -x "$TARGET/auri-espeak-voice" ]; then put 755 "$TARGET/auri-espeak-voice" "$DEST$PREFIX/lib/auri/auri-espeak-voice"; fi
# So it finds the one that is Eloquence, and that its languages in ../lib/auri/eloquence: without them Auri does not offer it.
if [ -x "$TARGET/auri-eloquence-voice" ]; then put 755 "$TARGET/auri-eloquence-voice" "$DEST$PREFIX/lib/auri/auri-eloquence-voice"; fi
if [ -f "$ELOQUENCE/klatt.tables" ]; then
  for file in "$ELOQUENCE"/*.evl "$ELOQUENCE/klatt.tables"; do put 644 "$file" "$DEST$PREFIX/lib/auri/eloquence/${file##*/}"; done
fi
# Auri finds its programs for Wine in ../lib/auri/wine beside its own.
for bits in 64 32; do
  host="$WINE/auri-wine-host$bits.exe"
  if [ -f "$host" ]; then put 644 "$host" "$DEST$PREFIX/lib/auri/wine/auri-wine-host$bits.exe"; fi
  hook="$WINE/auri-wine-hook$bits.dll"
  if [ -f "$hook" ]; then put 644 "$hook" "$DEST$PREFIX/lib/auri/wine/auri-wine-hook$bits.dll"; fi
  client="$WINE/nvdaControllerClient$bits.dll"
  if [ -f "$client" ]; then put 644 "$client" "$DEST$PREFIX/lib/auri/wine/nvdaControllerClient$bits.dll"; fi
done
# Auri finds its agent for Java programs in ../lib/auri/java beside its own, and beside the agent the library
# of machine code that loads it.
if [ -f "$JAVA/auri-java.jar" ]; then
  put 644 "$JAVA/auri-java.jar" "$DEST$PREFIX/lib/auri/java/auri-java.jar"
  if [ -f "$JAVA/libauri-java.so" ]; then put 755 "$JAVA/libauri-java.so" "$DEST$PREFIX/lib/auri/java/libauri-java.so"; fi
fi
filled "$ROOT/packaging/auri.desktop" "$DEST$PREFIX/share/applications/auri.desktop"
filled "$ROOT/packaging/auri-addon.desktop" "$DEST$PREFIX/share/applications/auri-addon.desktop"
put 644 "$ROOT/packaging/auri-addon.xml" "$DEST$PREFIX/share/mime/packages/auri-addon.xml"
filled "$ROOT/packaging/auri.service" "$DEST$UNITDIR/auri.service"
put 644 "$ROOT/LICENSE" "$DEST$LICENSEDIR/LICENSE"
OPENEVV="$ROOT/LICENSE-OpenEVV"; [ -f "$OPENEVV" ] || OPENEVV="$ROOT/crates/auri-eloquence-engine/LICENSE-OpenEVV"
put 644 "$OPENEVV" "$DEST$LICENSEDIR/LICENSE-OpenEVV"
MARK="$DEST$PREFIX/lib/auri/installed-as"
if [ -n "${AURI_INSTALLED_AS:-}" ]; then PUT+=("$MARK"); echo "$AURI_INSTALLED_AS" | install -Dm644 /dev/stdin "$MARK.new"; else rm -f "$MARK"; fi
# Auri itself last.
for program in auri-ui auri; do put 755 "$TARGET/$program" "$DEST$PREFIX/bin/$program"; done
fi
if [ "$WHAT" != auri ]; then
  F="$ROOT/config/auri-inputd"
  [ -x "$TARGET/auri-inputd" ] || { echo "$0: $TARGET/auri-inputd is not built" >&2; exit 1; }
  put 755 "$TARGET/auri-inputd" "$DEST$PREFIX/bin/auri-inputd"
  filled "$F/auri-inputd.service" "$DEST$PREFIX/lib/systemd/system/auri-inputd.service"
  put 644 "$F/auri-inputd.sysusers" "$DEST$PREFIX/lib/sysusers.d/auri-inputd.conf"
  put 644 "$F/auri-inputd.modules-load" "$DEST$PREFIX/lib/modules-load.d/auri-inputd.conf"
  put 644 "$F/60-auri-inputd.rules" "$DEST$PREFIX/lib/udev/rules.d/60-auri-inputd.rules"
  put 644 "$F/org.auri.inputd.policy" "$DEST$PREFIX/share/polkit-1/actions/org.auri.inputd.policy"
fi
sync "${PUT[@]/%/.new}"
for file in "${PUT[@]}"; do mv -f "$file.new" "$file"; done
