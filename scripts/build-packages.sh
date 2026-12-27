#!/usr/bin/env bash
# Make the packages of a release from its archive:
#
#   scripts/build-packages.sh deb|rpm|arch ARCHIVE OUTDIR
#
#   deb    auri_VERSION_ARCH.deb and auri-inputd_VERSION_ARCH.deb. Needs
#          dpkg-dev and the libraries the programs link, as packages:
#          dpkg-shlibdeps asks the package database which provides each. Made
#          on Ubuntu 24.04, the oldest system they are for.
#   rpm    auri-VERSION-1.ARCH.rpm and auri-inputd-VERSION-1.ARCH.rpm. Needs rpm.
#   arch   auri-VERSION-1-ARCH.pkg.tar.zst, the same of auri-inputd, and the
#          PKGBUILD. Needs makepkg, and not to be root.
#
# Nothing is compiled: every package carries the archive's programs byte for
# byte, laid out by the archive's own scripts/stage.sh. Run it on the
# processor the archive is for.
set -euo pipefail
fail() { echo "$0: $*" >&2; exit 1; }
[ $# = 3 ] || fail "usage: $0 deb|rpm|arch ARCHIVE OUTDIR"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
KIND="$1"; ARCHIVE="$(realpath "$2")"; mkdir -p "$3"; OUT="$(realpath "$3")"
NAME="$(basename "$ARCHIVE" .tar.gz)"
case "$NAME" in
  auri-*-linux-x86_64) ARCH=x86_64; DEB_ARCH=amd64 ;;
  auri-*-linux-aarch64) ARCH=aarch64; DEB_ARCH=arm64 ;;
  *) fail "$ARCHIVE is not named auri-VERSION-linux-ARCH.tar.gz" ;;
esac
VERSION="${NAME#auri-}"; VERSION="${VERSION%-linux-"$ARCH"}"
# A version before its release (1.1.0-rc.1) sorts before it when written with
# a tilde; pacman has no tilde and sorts letters first.
WORK="$(mktemp -d)"; trap 'rm -rf "$WORK"' EXIT
tar -xzf "$ARCHIVE" -C "$WORK"
RELEASE="$WORK/$NAME"; [ -x "$RELEASE/scripts/stage.sh" ] || fail "$ARCHIVE does not hold Auri"

deb() { # package what control-file
  local package="$1" stage="$WORK/debian/$1" version="${VERSION/-/\~}" shlibs size
  mkdir -p "$stage/DEBIAN"
  AURI_INSTALLED_AS=deb LICENSEDIR=/usr/share/doc/auri "$RELEASE/scripts/stage.sh" "$stage" /usr "$2"
  install -Dm644 "$ROOT/packaging/deb/copyright" "$stage/usr/share/doc/$package/copyright"
  if [ "$package" = auri ]; then rm "$stage/usr/share/doc/auri/LICENSE"; install -m644 "$RELEASE/CHANGELOG.md" "$stage/usr/share/doc/auri/"; fi
  # What the programs link, as the names of the packages that have it. Those for other systems are no part of it.
  mapfile -t elf < <(cd "$WORK" && find "debian/$package/usr" -type f -perm -u+x ! -path '*/java/*' -print | sed 's/^/-e/')
  printf 'Source: auri\n\nPackage: %s\nArchitecture: any\n' "$package" > "$WORK/debian/control"
  shlibs="$(cd "$WORK" && dpkg-shlibdeps -O "${elf[@]}" 2> "$WORK/shlibs.log")" || { cat "$WORK/shlibs.log" >&2; fail "the libraries $package needs could not be worked out"; }
  shlibs="${shlibs#shlibs:Depends=}"; [ -n "$shlibs" ] || fail "$package seems to need no library"
  size="$(du -sk --exclude=DEBIAN "$stage" | cut -f1)"
  sed -e "s|@VERSION@|$version|" -e "s|@ARCH@|$DEB_ARCH|" -e "s|@INSTALLED_SIZE@|$size|" -e "s/@SHLIBS@/${shlibs//|/\\|}/" "$ROOT/packaging/deb/$3" > "$stage/DEBIAN/control"
  if [ "$package" = auri-inputd ]; then
    for script in postinst prerm postrm; do install -m755 "$ROOT/packaging/deb/inputd.$script" "$stage/DEBIAN/$script"; done
  fi
  # Named with the hyphen: GitHub writes a tilde in the name of a file as a dot.
  local file="$OUT/${package}_${VERSION}_$DEB_ARCH.deb"
  dpkg-deb --root-owner-group --build "$stage" "$file" > /dev/null
  echo "$file"; echo "  Depends: $(dpkg-deb --field "$file" Depends)"
}

rpm_packages() {
  local version="${VERSION/-/\~}" top="$WORK/rpm" package
  mkdir -p "$top/SPECS" "$top/SOURCES"; ln -s "$RELEASE" "$top/SOURCES/$NAME"
  sed -e "s|@VERSION@|$version|" -e "s|@NAME@|$NAME|" "$ROOT/packaging/rpm/auri.spec.in" > "$top/SPECS/auri.spec"
  rpmbuild --quiet -bb --target "$ARCH" --define "_topdir $top" "$top/SPECS/auri.spec"
  for package in auri auri-inputd; do
    cp "$top/RPMS/$ARCH/$package-$version-1.$ARCH.rpm" "$OUT/$package-$VERSION-1.$ARCH.rpm"
    echo "$OUT/$package-$VERSION-1.$ARCH.rpm"; echo "  Requires: $(rpm -qp --requires "$OUT/$package-$VERSION-1.$ARCH.rpm" | grep -v '^rpmlib(' | tr '\n' ' ')"
  done
  rpm -qp --requires "$OUT/auri-$VERSION-1.$ARCH.rpm" | grep '^libgtk-4\.so\.1()' > /dev/null || fail "the rpm does not require GTK 4"
}

arch_packages() {
  local version="${VERSION/-/}" sum
  sum="$(sha256sum "$ARCHIVE" | cut -d ' ' -f 1)"; mkdir "$WORK/arch"; cp "$ARCHIVE" "$WORK/arch/"
  sed -e "s|@VERSION@|$version|" -e "s|@TAG@|$VERSION|" -e "s|@NAME@|$NAME|g" -e "s|@ARCH@|$ARCH|" -e "s|@SHA256@|$sum|" "$ROOT/packaging/arch/PKGBUILD.in" > "$WORK/arch/PKGBUILD"
  # Without looking for what Auri needs to run: nothing of it is needed to pack it.
  (cd "$WORK/arch" && PKGDEST="$OUT" makepkg --nodeps --noconfirm)
  cp "$WORK/arch/PKGBUILD" "$OUT/PKGBUILD"; ls "$OUT"/auri*.pkg.tar.zst "$OUT/PKGBUILD"
}

case "$KIND" in
  deb) deb auri auri control.in; deb auri-inputd inputd inputd.control.in ;;
  rpm) rpm_packages ;;
  arch) arch_packages ;;
  *) fail "$KIND is none of deb, rpm, arch" ;;
esac
