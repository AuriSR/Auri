#!/usr/bin/env bash
# Have every kind of installation update itself, in fresh containers: Auri is
# installed from a release, finds a version 9.9.9 that is served in the
# container, downloads it and installs it. That version is a program that only
# says its version.
#
#   scripts/test-updates.sh DIR ARCH [deb|rpm|arch|installer...]
#
# DIR and ARCH as for scripts/test-packages.sh, which tests what is installed.
# Needs Docker and the network. See docs/developer/updates.md.
set -euo pipefail
fail() { echo "$0: $*" >&2; exit 1; }
[ $# -ge 2 ] || fail "usage: $0 DIR x86_64|aarch64 [deb|rpm|arch|installer...]"
DIR="$(realpath "$1")"; ARCH="$2"; shift 2
case "$ARCH" in x86_64) DEB_ARCH=amd64;; aarch64) DEB_ARCH=arm64;; *) fail "unknown processor $ARCH";; esac
[ $# -gt 0 ] || set -- deb rpm arch installer
MEMORY="${TEST_MEMORY:-4g}"; CPUS="${TEST_CPUS:-2}"

# shellcheck disable=SC2016 # expanded in the container
COMMON='
  export AURI_RELEASES=http://127.0.0.1:8000
  R=/release/download/v9.9.9; mkdir -p "$R" /release/latest/download; cd /tmp
  new_program() { printf "#!/bin/sh\necho auri 9.9.9\n" >"$1"; chmod 755 "$1"; }
  # A user who may use sudo, on a terminal, where nothing else asks for a password.
  ready() {
    # The archive names the version of a release.
    [ -e "$R/auri-9.9.9-linux-$ARCH.tar.gz" ] || : >"$R/auri-9.9.9-linux-$ARCH.tar.gz"
    (cd "$R" && sha256sum *) >/release/latest/download/SHA256SUMS
    python3 -m http.server -b 127.0.0.1 -d /release 8000 >/dev/null 2>&1 &
    id tester >/dev/null 2>&1 || useradd -m tester
    mkdir -p /etc/sudoers.d; echo "tester ALL=(ALL) NOPASSWD:ALL" >/etc/sudoers.d/tester; sleep 1
  }
  updated() { # program, kind
    su tester -c "$1 update check" | grep -q "^Auri 9.9.9 is available" || { echo "it does not find the new version"; exit 1; }
    su tester -c "script -qec \"$1 update install\" /tmp/said </dev/null >/dev/null" || { cat /tmp/said; exit 1; }
    grep -aq "Auri 9.9.9 is installed" /tmp/said || { cat /tmp/said; exit 1; }
    test "$("$1" --version)" = "auri 9.9.9"
    test "$(cat "${1%/bin/auri}/lib/auri/installed-as")" = "$2"
    test ! -e /var/cache/auri-update-*; echo "updated itself"
  }
'

in_container() { # what image script
  echo "== $1 on $2"
  docker run --rm --cpus "$CPUS" --memory "$MEMORY" -v "$DIR:/dist:ro" -e "ARCH=$ARCH" -e "DEB_ARCH=$DEB_ARCH" "$2" sh -euc "$COMMON$3"
}

# shellcheck disable=SC2016
test_deb() {
  in_container "the deb packages" ubuntu:24.04 '
    export DEBIAN_FRONTEND=noninteractive; apt-get update -qq
    apt-get install -y -qq --no-install-recommends sudo bsdutils python3 /dist/auri_*_$DEB_ARCH.deb /dist/auri-inputd_*_$DEB_ARCH.deb >/dev/null 2>&1
    for package in auri auri-inputd; do
      dpkg-deb -R /dist/${package}_*_$DEB_ARCH.deb $package; sed -i "s/^Version: .*/Version: 9.9.9/" $package/DEBIAN/control
      [ $package != auri ] || new_program auri/usr/bin/auri
      dpkg-deb --root-owner-group -Znone -b $package "$R/${package}_9.9.9_$DEB_ARCH.deb" >/dev/null
    done
    ready; updated /usr/bin/auri deb
    test "$(dpkg-query -W -f "\${Version}" auri-inputd)" = 9.9.9'
}

# A package that has only the program and what it was installed as.
# shellcheck disable=SC2016
RPM='
  mkdir -p tree; new_program tree/auri; echo rpm >tree/installed-as
  printf "%s\n" "Name: auri" "Version: 9.9.9" "Release: 1" "Summary: x" "License: x" "AutoReqProv: no" "%description" "x" "%install" \
    "install -Dm755 /tmp/tree/auri %{buildroot}/usr/bin/auri" "install -Dm644 /tmp/tree/installed-as %{buildroot}/usr/lib/auri/installed-as" \
    "%files" "/usr/bin/auri" "/usr/lib/auri/installed-as" >auri.spec
  rpmbuild -bb --quiet --define "_rpmdir /tmp/rpms" --define "_rpmfilename %%{NAME}-%%{VERSION}-%%{RELEASE}.$ARCH.rpm" auri.spec >/dev/null 2>&1
  cp rpms/auri-9.9.9-1.$ARCH.rpm "$R/"; ready; updated /usr/bin/auri rpm'
test_rpm() {
  local auri; auri="$(basename "$(ls "$DIR"/auri-[0-9]*."$ARCH".rpm)")"
  in_container "the rpm package" fedora:44 "dnf install -y -q sudo python3 rpm-build util-linux-script /dist/$auri >/dev/null 2>&1; $RPM"
  in_container "the rpm package" opensuse/leap:16.0 "zypper -n -q install --allow-unsigned-rpm sudo python3 rpm-build util-linux gawk /dist/$auri >/dev/null 2>&1; $RPM"
}

# shellcheck disable=SC2016
test_arch() {
  [ "$ARCH" = x86_64 ] || { echo "== Arch Linux is for x86_64 only"; return; }
  in_container "the Arch package" archlinux:latest '
    pacman -Syu --noconfirm sudo python >/dev/null 2>&1; pacman -U --noconfirm /dist/auri-[0-9]*.pkg.tar.zst >/dev/null 2>&1
    mkdir tree; bsdtar -xf /dist/auri-[0-9]*.pkg.tar.zst -C tree; rm -f tree/.MTREE; new_program tree/usr/bin/auri
    sed -i "s/^pkgver = .*/pkgver = 9.9.9-1/" tree/.PKGINFO
    (cd tree && bsdtar --zstd -cf "$R/auri-9.9.9-1-x86_64.pkg.tar.zst" .PKGINFO usr)
    ready; updated /usr/bin/auri arch'
}

# In a home folder no password is needed, and in /usr/local sudo is.
# shellcheck disable=SC2016
test_installer() {
  in_container "the installer" ubuntu:24.04 '
    export DEBIAN_FRONTEND=noninteractive; apt-get update -qq; apt-get install -y -qq --no-install-recommends sudo bsdutils python3 >/dev/null 2>&1
    name=$(basename /dist/auri-*-linux-$ARCH.tar.gz .tar.gz); new=auri-9.9.9-linux-$ARCH
    tar -xzf "/dist/$name.tar.gz"; mv "$name" "$new"; new_program "$new/bin/auri"; tar -czf "$R/$new.tar.gz" "$new"; cp /dist/install.sh "$R/"
    ready; cp "/dist/$name.tar.gz" /dist/install.sh /tmp/; chmod a+r /tmp/install.sh /tmp/*.tar.gz
    su tester -c "script -qec \"sh /tmp/install.sh --archive /tmp/$name.tar.gz --yes\" /dev/null </dev/null >/dev/null"
    rm -f /tmp/said; updated /home/tester/.local/bin/auri installer
    test -z "$(find /home/tester/.local -user root)"
    sh /tmp/install.sh --archive "/tmp/$name.tar.gz" --prefix /usr/local --yes </dev/null >/dev/null 2>&1
    rm -f /tmp/said; updated /usr/local/bin/auri installer
    test -z "$(find /home/tester/.local -user root)"'
}

for what in "$@"; do
  case "$what" in deb|rpm|arch|installer) "test_$what";; *) fail "$what is none of deb, rpm, arch, installer";; esac
done
