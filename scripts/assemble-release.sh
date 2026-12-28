#!/usr/bin/env bash
# Put a release archive together from what was built here:
#   dist/auri-VERSION-linux-ARCH.tar.gz
# with the programs, Eloquence's languages and the parts for Wine and Java where they were built, the
# files stage.sh and install-auri-inputd.sh lay out, and those two scripts.
# Every other form of the release (deb, rpm, Arch package) is made from it.
#
#   scripts/assemble-release.sh [--need-parts]
#
# --need-parts fails when a part for Eloquence, Wine or Java is missing, instead of
# leaving it out. Build first: cargo build --release, eloquence/build.sh, wine/build.sh, java/build.sh.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"; cd "$ROOT"
NEED=0; [ "${1:-}" != --need-parts ] || NEED=1
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)"
ARCH="$(uname -m)"; NAME="auri-$VERSION-linux-$ARCH"
TARGET="${CARGO_TARGET_DIR:-$ROOT/target}/release"
STAGE="$(mktemp -d)"; trap 'rm -rf "$STAGE"' EXIT
T="$STAGE/$NAME"

missing() { echo "$0: $1 is not built" >&2; exit 1; }
for program in auri auri-ui auri-inputd auri-espeak-voice auri-eloquence-voice; do
  [ -x "$TARGET/$program" ] || missing "$TARGET/$program"
  install -Dm755 -t "$T/bin" "$TARGET/$program"
  # The names of the functions stay, for the backtrace of a crash; the lines go, which are three quarters of the size.
  strip --strip-debug "$T/bin/$program"
done
said="$("$T/bin/auri" --version)"
[ "$said" = "auri $VERSION" ] || { echo "$0: the program says '$said' and Cargo.toml $VERSION: build it again" >&2; exit 1; }
part() { # folder mode file
  if [ -f "target/$1/$3" ]; then install -Dm"$2" -t "$T/$1" "target/$1/$3"; elif [ "$NEED" = 1 ]; then missing "target/$1/$3"; fi
}
if [ "$ARCH" = x86_64 ]; then # Windows programs run on it only
  for bits in 64 32; do for file in auri-wine-host$bits.exe auri-wine-hook$bits.dll nvdaControllerClient$bits.dll; do part wine 644 "$file"; done; done
fi
while read -r _ file; do part eloquence 644 "$file"; done < eloquence/SHA256SUMS
part java 644 auri-java.jar; part java 755 libauri-java.so
install -Dm755 -t "$T/scripts" scripts/stage.sh scripts/install-auri-inputd.sh
install -Dm644 -t "$T/packaging" packaging/auri.desktop packaging/auri.service packaging/auri-addon.desktop packaging/auri-addon.xml
install -Dm644 -t "$T/config/auri-inputd" config/auri-inputd/*
install -Dm644 -t "$T" LICENSE crates/auri-eloquence-engine/LICENSE-OpenEVV README.md CHANGELOG.md
mkdir -p dist
# The same archive from the same files: sorted, owned by nobody, dated as the commit.
DATE="@$(git log -1 --format=%ct 2>/dev/null || date +%s)"
tar -C "$STAGE" --sort=name --owner=0 --group=0 --numeric-owner --mtime="$DATE" -cf - "$NAME" | gzip -n9 > "dist/$NAME.tar.gz"
echo "dist/$NAME.tar.gz"
