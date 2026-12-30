#!/usr/bin/env bash
# Have every kind of installation update itself, in fresh containers: Auri is
# installed from a release, finds a newer one that is served in the container,
# downloads it and installs it.
#
#   scripts/test-updates.sh DIR ARCH [--from DIR|latest] [deb|rpm|arch|installer...]
#
# DIR and ARCH as for scripts/test-packages.sh, which tests what is installed.
# Without --from, the Auri in DIR updates itself to a version 9.9.9, a program
# that only says its version. With it, the release in the other directory, or
# the latest one on GitHub (which needs `gh`), updates itself to the files in
# DIR as they are: the names and options an Auri looks for are those of the day
# it was released. Needs Docker and the network. See docs/developer/updates.md.
set -euo pipefail
fail() { echo "$0: $*" >&2; exit 1; }
[ $# -ge 2 ] || fail "usage: $0 DIR x86_64|aarch64 [--from DIR|latest] [deb|rpm|arch|installer...]"
DIR="$(realpath "$1")"; ARCH="$2"; shift 2
case "$ARCH" in x86_64) DEB_ARCH=amd64;; aarch64) DEB_ARCH=arm64;; *) fail "unknown processor $ARCH";; esac
MEMORY="${TEST_MEMORY:-4g}"; CPUS="${TEST_CPUS:-2}"
version_in() { local name; name="$(basename "$(ls "$1"/auri-*-linux-"$ARCH".tar.gz)")"; name="${name#auri-}"; echo "${name%-linux-*}"; }

BEFORE="$DIR"; NEW=9.9.9; REAL=no
if [ "${1:-}" = --from ]; then
  FROM="${2:?--from needs a directory or latest}"; shift 2; NEW="$(version_in "$DIR")"; REAL=yes
  if [ "$FROM" = latest ]; then
    TAG="$(gh release view -R whoknowsla/Auri --json tagName -q .tagName)"
    # 1.0.0 does not update itself yet. A rehearsal has the version of the release that is out.
    if [ "$TAG" = v1.0.0 ] || [ "$(printf '%s\n' "$NEW" "${TAG#v}" | sort -V | tail -1)" = "${TAG#v}" ]; then
      echo "== $TAG, the latest release, cannot update itself to $NEW: skipped"; exit 0
    fi
    FROM="$(mktemp -d)"; trap 'rm -rf "$FROM"' EXIT
    gh release download "$TAG" -R whoknowsla/Auri -D "$FROM"; chmod a+rx "$FROM"
  fi
  BEFORE="$(realpath "$FROM")"
fi
[ $# -gt 0 ] || set -- deb rpm arch installer

# shellcheck disable=SC2016 # expanded in the container
COMMON='
  export AURI_RELEASES=http://127.0.0.1:8000
  R=/release/download/v$NEW; mkdir -p "$R" /release/latest/download; cd /tmp
  new_program() { printf "#!/bin/sh\necho auri $NEW\n" >"$1"; chmod 755 "$1"; }
  # The files that are to be published, as they are; or no, and they are made up.
  real() { [ "$REAL" = yes ] && cp /dist/* "$R/"; }
  # A user who may use sudo, on a terminal, where nothing else asks for a password.
  ready() {
    # The archive names the version of a release.
    [ -e "$R/auri-$NEW-linux-$ARCH.tar.gz" ] || : >"$R/auri-$NEW-linux-$ARCH.tar.gz"
    [ "$REAL" = yes ] || printf "## %s - 2026-12-31\n\n- It is faster. By half.\n" "$NEW" >"$R/CHANGELOG.md"
    rm -f "$R/SHA256SUMS"; (cd "$R" && sha256sum *) >/release/latest/download/SHA256SUMS
    python3 -m http.server -b 127.0.0.1 -d /release 8000 >/dev/null 2>&1 &
    id tester >/dev/null 2>&1 || useradd -m tester
    mkdir -p /etc/sudoers.d; echo "tester ALL=(ALL) NOPASSWD:ALL" >/etc/sudoers.d/tester; sleep 1
  }
  updated() { # program, kind
    su tester -c "$1 update check" | grep "^Auri $NEW is available" >/dev/null || { echo "it does not find the new version"; exit 1; }
    [ "$REAL" = yes ] || su tester -c "$1 update check" | grep "^It is faster\.$" >/dev/null || { echo "it does not say what is new"; exit 1; }
    su tester -c "script -qec \"$1 update install\" /tmp/said </dev/null >/dev/null" || { cat /tmp/said; exit 1; }
    grep -aq "Auri $NEW is installed\." /tmp/said || { cat /tmp/said; exit 1; }
    test "$($1 --version)" = "auri $NEW"
    test "$(cat "${1%/bin/auri}/lib/auri/installed-as")" = "$2"
    test ! -e /var/cache/auri-update-*; echo "updated itself"
  }
'

in_container() { # what image script
  echo "== $1 on $2: from $(version_in "$BEFORE") to $NEW"
  docker run --rm --cpus "$CPUS" --memory "$MEMORY" -v "$BEFORE:/before:ro" -v "$DIR:/dist:ro" \
    -e "ARCH=$ARCH" -e "DEB_ARCH=$DEB_ARCH" -e "NEW=$NEW" -e "REAL=$REAL" "$2" sh -euc "$COMMON$3"
}

# shellcheck disable=SC2016
test_deb() {
  in_container "the deb packages" ubuntu:24.04 '
    export DEBIAN_FRONTEND=noninteractive; apt-get update -qq
    apt-get install -y -qq --no-install-recommends sudo bsdutils python3 /before/auri_*_$DEB_ARCH.deb /before/auri-inputd_*_$DEB_ARCH.deb >/dev/null 2>&1
    real || for package in auri auri-inputd; do
      dpkg-deb -R /before/${package}_*_$DEB_ARCH.deb $package; sed -i "s/^Version: .*/Version: $NEW/" $package/DEBIAN/control
      [ $package != auri ] || new_program auri/usr/bin/auri
      dpkg-deb --root-owner-group -Znone -b $package "$R/${package}_${NEW}_$DEB_ARCH.deb" >/dev/null
    done
    ready; updated /usr/bin/auri deb
    test "$(dpkg-query -W -f "\${Version}" auri-inputd)" = $NEW'
}

# A package that has only the program and what it was installed as.
# shellcheck disable=SC2016
RPM='
  made_up() {
    mkdir -p tree; new_program tree/auri; echo rpm >tree/installed-as
    printf "%s\n" "Name: auri" "Version: $NEW" "Release: 1" "Summary: x" "License: x" "AutoReqProv: no" "%description" "x" "%install" \
      "install -Dm755 /tmp/tree/auri %{buildroot}/usr/bin/auri" "install -Dm644 /tmp/tree/installed-as %{buildroot}/usr/lib/auri/installed-as" \
      "%files" "/usr/bin/auri" "/usr/lib/auri/installed-as" >auri.spec
    rpmbuild -bb --quiet --define "_rpmdir /tmp/rpms" --define "_rpmfilename %%{NAME}-%%{VERSION}-%%{RELEASE}.$ARCH.rpm" auri.spec >/dev/null 2>&1
    cp rpms/auri-$NEW-1.$ARCH.rpm "$R/"
  }
  real || made_up; ready; updated /usr/bin/auri rpm'
test_rpm() {
  local auri; auri="$(basename "$(ls "$BEFORE"/auri-[0-9]*."$ARCH".rpm)")"
  in_container "the rpm package" fedora:44 "dnf install -y -q sudo python3 rpm-build util-linux-script /before/$auri >/dev/null 2>&1; $RPM"
  in_container "the rpm package" opensuse/leap:16.0 "zypper -n -q install --allow-unsigned-rpm sudo python3 rpm-build util-linux gawk /before/$auri >/dev/null 2>&1; $RPM"
}

# shellcheck disable=SC2016
test_arch() {
  [ "$ARCH" = x86_64 ] || { echo "== Arch Linux is for x86_64 only"; return; }
  in_container "the Arch package" archlinux:latest '
    pacman -Syu --noconfirm sudo python >/dev/null 2>&1; pacman -U --noconfirm /before/auri-[0-9]*.pkg.tar.zst >/dev/null 2>&1
    made_up() {
      mkdir tree; bsdtar -xf /before/auri-[0-9]*.pkg.tar.zst -C tree; rm -f tree/.MTREE; new_program tree/usr/bin/auri
      sed -i "s/^pkgver = .*/pkgver = $NEW-1/" tree/.PKGINFO
      (cd tree && bsdtar --zstd -cf "$R/auri-$NEW-1-x86_64.pkg.tar.zst" .PKGINFO usr)
    }
    real || made_up; ready; updated /usr/bin/auri arch'
}

# In a home folder no password is needed, and root is refused, whose files would be left there. In /usr/local sudo is needed.
# shellcheck disable=SC2016
test_installer() {
  in_container "the installer" ubuntu:24.04 '
    export DEBIAN_FRONTEND=noninteractive; apt-get update -qq; apt-get install -y -qq --no-install-recommends sudo bsdutils python3 >/dev/null 2>&1
    name=$(basename /before/auri-*-linux-$ARCH.tar.gz .tar.gz); new=auri-$NEW-linux-$ARCH
    made_up() {
      tar -xzf "/before/$name.tar.gz"; mv "$name" "$new"; new_program "$new/bin/auri"; tar -czf "$R/$new.tar.gz" "$new"; cp /before/install.sh "$R/"
    }
    real || made_up
    ready; cp "/before/$name.tar.gz" /before/install.sh /tmp/; chmod a+r /tmp/install.sh /tmp/*.tar.gz
    su tester -c "script -qec \"sh /tmp/install.sh --archive /tmp/$name.tar.gz --yes\" /dev/null </dev/null >/dev/null"
    ! /home/tester/.local/bin/auri update install >/tmp/said 2>&1; grep -q "another user" /tmp/said || { cat /tmp/said; exit 1; }
    rm -f /tmp/said; updated /home/tester/.local/bin/auri installer
    test -z "$(find /home/tester/.local -user root)"
    sh /tmp/install.sh --archive "/tmp/$name.tar.gz" --prefix /usr/local --yes </dev/null >/dev/null 2>&1
    rm -f /tmp/said; updated /usr/local/bin/auri installer
    test -z "$(find /home/tester/.local -user root)"'
}

for what in "$@"; do
  case "$what" in deb|rpm|arch|installer) "test_$what";; *) fail "$what is none of deb, rpm, arch, installer";; esac
done
