#!/usr/bin/env bash
# Install everything a release offers in fresh containers of the systems it is
# for, and check that what was installed starts and is removed again:
#
#   scripts/test-packages.sh DIR ARCH [deb|rpm|arch|installer...]
#
# DIR holds the files of the release for ARCH (x86_64 or aarch64). Needs Docker
# and the network. Starting a program loads every library it links, so a
# missing package or one that is too old shows. The release workflow runs this
# before anything is published.
set -euo pipefail
fail() { echo "$0: $*" >&2; exit 1; }
[ $# -ge 2 ] || fail "usage: $0 DIR x86_64|aarch64 [deb|rpm|arch|installer...]"
DIR="$(realpath "$1")"; ARCH="$2"; shift 2
case "$ARCH" in x86_64) DEB_ARCH=amd64;; aarch64) DEB_ARCH=arm64;; *) fail "unknown processor $ARCH";; esac
ARCHIVE="$(basename "$(ls "$DIR"/auri-*-linux-"$ARCH".tar.gz)")"; NAME="${ARCHIVE%.tar.gz}"
VERSION="${NAME#auri-}"; VERSION="${VERSION%-linux-"$ARCH"}"
[ $# -gt 0 ] || set -- deb rpm arch installer
MEMORY="${TEST_MEMORY:-4g}"; CPUS="${TEST_CPUS:-2}"

in_container() { # what image script
  echo "== $1 on $2"
  docker run --rm --cpus "$CPUS" --memory "$MEMORY" -v "$DIR:/dist:ro" -e "NAME=$NAME" -e "VERSION=$VERSION" -e "ARCH=$ARCH" "$2" sh -euc "$ABSENT$3"
}

# "! test" does not end a script that ends at the first failure, so this says it.
# shellcheck disable=SC2016
ABSENT='absent() { for file in "$@"; do if [ -e "$file" ]; then echo "$file is there"; exit 1; fi; done; }
'
# What an installation must have, wherever it is: P is the prefix, K how it was installed.
# shellcheck disable=SC2016 # expanded in the container
INSTALLED='
  test "$("$P/bin/auri" --version)" = "auri $VERSION"
  "$P/bin/auri" config check >/dev/null
  test "$(cat "$P/lib/auri/installed-as")" = "$K"; "$P/bin/auri" update status >/dev/null
  for program in "$P/bin/auri" "$P/bin/auri-ui" "$P/lib/auri/auri-espeak-voice"; do
    test -x "$program"; if ldd "$program" | grep "not found"; then echo "$program lacks a library"; exit 1; fi
  done
  tar -xzf "/dist/$NAME.tar.gz" -C "${TMPDIR:-/tmp}"
  cmp "${TMPDIR:-/tmp}/$NAME/bin/auri" "$P/bin/auri"
  test -f "$P/lib/auri/java/auri-java.jar"
  test "$("$P/lib/auri/auri-eloquence-voice" "$P/lib/auri/eloquence" list | wc -l)" = 80 # 10 languages with 8 voices each
  if [ "$ARCH" = x86_64 ]; then test -f "$P/lib/auri/wine/auri-wine-host64.exe"; fi
  grep -q "^Exec=$P/bin/auri" "$P/share/applications/auri.desktop"
'
# The packages of the key helper: its files and its user are there, and it is not turned on.
# shellcheck disable=SC2016
HELPER='
  if ldd /usr/bin/auri-inputd | grep "not found"; then exit 1; fi
  getent passwd auri-inputd >/dev/null || { echo "no user auri-inputd"; exit 1; }
  test -f /usr/lib/systemd/system/auri-inputd.service
  absent /etc/systemd/system/multi-user.target.wants/auri-inputd.service
'
GONE='absent /usr/bin/auri /usr/lib/auri /usr/bin/auri-inputd; echo "installed, started, removed"'
# The installer leaves alone what the package manager installed.
# shellcheck disable=SC2016
GUARD='
  if sh /dist/install.sh --uninstall --prefix /usr </dev/null >/tmp/guard 2>&1; then echo "the installer removed a package"; exit 1; fi
  grep -q "package manager" /tmp/guard; test -x /usr/bin/auri
'

test_deb() {
  local image
  for image in ubuntu:24.04 debian:13; do
    in_container "the deb packages" "$image" "
      export DEBIAN_FRONTEND=noninteractive; apt-get update -qq
      apt-get install -y -qq --no-install-recommends /dist/auri_*_$DEB_ARCH.deb /dist/auri-inputd_*_$DEB_ARCH.deb >/dev/null 2>&1
      P=/usr; K=deb; $INSTALLED $HELPER $GUARD
      apt-get purge -y -qq auri auri-inputd >/dev/null 2>&1; $GONE"
  done
}

test_rpm() {
  local image
  in_container "the rpm packages" fedora:44 "
    dnf install -y -q diffutils /dist/auri-*.$ARCH.rpm >/dev/null 2>&1
    P=/usr; K=rpm; $INSTALLED $HELPER $GUARD
    dnf remove -y -q auri auri-inputd >/dev/null 2>&1; $GONE"
  # zypper refuses a package that is not signed unless told; the release has checksums and attestations instead.
  for image in opensuse/leap:16.0 opensuse/tumbleweed; do
    in_container "the rpm packages" "$image" "
      zypper --non-interactive --quiet install --allow-unsigned-rpm diffutils tar gzip /dist/auri-*.$ARCH.rpm >/dev/null 2>&1
      P=/usr; K=rpm; $INSTALLED $HELPER $GUARD
      zypper --non-interactive --quiet remove auri auri-inputd >/dev/null 2>&1; $GONE"
  done
}

test_arch() {
  [ "$ARCH" = x86_64 ] || { echo "== Arch Linux is for x86_64 only"; return; }
  in_container "the Arch packages" archlinux:latest "
    pacman -Syu --noconfirm diffutils >/dev/null 2>&1
    pacman -U --noconfirm /dist/auri-*.pkg.tar.zst >/dev/null 2>&1
    P=/usr; K=arch; $INSTALLED $HELPER $GUARD
    pacman -Rn --noconfirm auri auri-inputd >/dev/null 2>&1; $GONE"
}

# The installer as a user runs it, from a release on disk instead of the download.
# shellcheck disable=SC2016
AS_USER='
  set -eu; '"$ABSENT"'
  P=$HOME/.local; K=installer; A=/tmp/release/$NAME.tar.gz; cd /; export TMPDIR=$HOME
  no() { echo "$1"; cat "$HOME/said"; exit 1; }
  # Missing packages: with nobody to ask, nothing is installed and the command is told.
  if sh /dist/install.sh --archive "$A" </dev/null >"$HOME/said" 2>&1; then no "it installed without what Auri needs"; fi
  grep -q "no terminal to ask" "$HOME/said" || no "it did not say why"
  # On a terminal, everything it and the package manager print is whole lines: none is drawn over itself.
  script -qec "sh /dist/install.sh --archive $A --yes" "$HOME/said" </dev/null >/dev/null || no "it failed"
  if tr -d "\n" <"$HOME/said" | grep -q "$(printf "\r[^\r]")" && sed "s/\r*$//" "$HOME/said" | grep -q "$(printf "\r")"; then no "a line was drawn over itself"; fi
  grep -q "^Installed Auri $VERSION in $P" "$HOME/said" || no "it did not say that it is done"
  '"$INSTALLED"'
  grep -q "^ExecStart=$P/bin/auri" "$HOME/.config/systemd/user/auri.service"
  # Again: an update over what is there.
  printf "#!/bin/sh\necho auri 0.0.9\n" >"$P/bin/auri"
  sh /dist/install.sh --archive "$A" </dev/null >"$HOME/said" 2>&1 || no "it failed to update"
  grep -q "^Updated Auri in $P from 0.0.9 to $VERSION" "$HOME/said" || no "it did not say what it updated"
  grep -q "^No graphical session was found" "$HOME/said" || no "it did not say that it found no session"
  # In a Wayland session the key helper is spoken of, and is not for a system without systemd.
  XDG_SESSION_TYPE=wayland sh /dist/install.sh --archive "$A" </dev/null >"$HOME/said" 2>&1
  grep -q "^This is a Wayland session" "$HOME/said" || no "it did not find the Wayland session"
  grep -q "both Shift keys and press Escape" "$HOME/said" || no "the emergency keys were not told"
  grep -q "service of systemd" "$HOME/said" || no "it did not say why there is no key helper"
  # On a console the login service tells the kind of session, whatever DISPLAY says; an X11 session needs nothing.
  mkdir -p "$HOME/told"
  printf "#!/bin/sh\ncase \$1 in show-user) echo 1 2;; *) test \$2 = 1 && echo tty || echo \$KIND;; esac\n" >"$HOME/told/loginctl"
  chmod +x "$HOME/told/loginctl"
  for kind in wayland x11; do
    PATH=$HOME/told:$PATH KIND=$kind XDG_SESSION_TYPE=tty DISPLAY=:0 sh /dist/install.sh --archive "$A" </dev/null >"$HOME/said-$kind" 2>&1
  done
  grep -q "^This is a Wayland session" "$HOME/said-wayland" || no "it did not ask the login service"
  grep -q "^This is an X11 session. Auri needs nothing else here" "$HOME/said-x11" || no "it did not find the X11 session"
  if grep -q "key helper" "$HOME/said-x11"; then no "it spoke of the key helper in an X11 session"; fi
  # Nobody is asked for a key helper they said no to.
  XDG_SESSION_TYPE=wayland sh /dist/install.sh --archive "$A" --no-key-helper </dev/null >"$HOME/said" 2>&1
  if grep -q "key helper" "$HOME/said"; then no "it spoke of a key helper that is not wanted"; fi
  # A download that was changed is not installed.
  if sh /dist/install.sh --archive "/tmp/bad/$NAME.tar.gz" --yes </dev/null >"$HOME/said" 2>&1; then no "it installed a changed download"; fi
  grep -q checksum "$HOME/said"
  mkdir -p "$HOME/.config/auri"; : >"$HOME/.config/auri/config.toml"
  sh /dist/install.sh --uninstall </dev/null >"$HOME/said" 2>&1
  absent "$P/bin/auri" "$P/lib/auri" "$P/share/applications/auri.desktop" "$HOME/.config/systemd/user/auri.service"; test -f "$HOME/.config/auri/config.toml"
  echo "installed, updated, refused a changed download, removed"
'

# The key helper, installed by root where systemd is only played: what went wrong the first time is put right the next.
# shellcheck disable=SC2016
KEY_HELPER='
  T=/tmp/played; H=/usr/local/bin/auri-inputd; U=/etc/systemd/system/auri-inputd.service; mkdir -p "$T" /run/systemd/system
  no() { echo "$1"; cat /tmp/said "$T/log"; exit 1; }
  played() { printf "#!/bin/sh\n%s\n" "$2" >"$T/$1"; chmod +x "$T/$1"; }
  # Each call is written down, and fails when it is named in the file "fails".
  for name in systemctl systemd-sysusers modprobe pkaction; do
    played "$name" "echo \"$name \$1\" >>$T/log; ! grep -qsxF \"$name \$1\" $T/fails"
  done
  # No wl-clipboard is to be had, which is no reason to go without the keys.
  for name in apt-get dnf zypper pacman; do
    if real=$(command -v "$name"); then played "$name" "case \"\$*\" in *wl-clipboard*) exit 1 ;; esac; exec $real \"\$@\""; fi
  done
  auri() { : >"$T/log"; PATH=$T:$PATH XDG_SESSION_TYPE=wayland sh /dist/install.sh "$@" </dev/null >/tmp/said 2>&1; }
  A=--archive=/tmp/release/$NAME.tar.gz
  echo "systemd-sysusers /etc/sysusers.d/auri-inputd.conf" >"$T/fails"; auri "$A"
  grep -q "^The key helper could not be installed" /tmp/said || no "it did not say that the key helper failed"
  grep -q "clipboard in this session.*wl-clipboard" /tmp/said || no "it did not say that the clipboard is missing"
  absent "$H"
  : >"$T/fails"; auri "$A"
  test -x "$H" || no "a failed installation of the key helper was not made good"
  grep -qx "systemctl enable" "$T/log" && grep -qx "systemctl restart" "$T/log" || no "the key helper was not turned on"
  # The same version is left as it is, unless it is asked for, or something of it is missing.
  auri "$A"; if grep -q "systemctl enable" "$T/log"; then no "a key helper that may be turned off was turned on"; fi
  auri "$A" --key-helper; grep -qx "systemctl enable" "$T/log" || no "the key helper was asked for and not turned on"
  rm "$U"; auri "$A"; grep -qx "systemctl enable" "$T/log" && test -f "$U" || no "half a key helper was left as it is"
  printf "systemctl restart\nsystemctl is-active\n" >"$T/fails"; auri "$A" --key-helper
  grep -q "installed but did not start. See: journalctl" /tmp/said || no "it did not say that the key helper does not start"
  auri --uninstall --yes; absent "$H" "$U"
'

test_installer() {
  local image setup
  # A user who may use sudo.
  # shellcheck disable=SC2016
  setup='
    mkdir -p /tmp/release /tmp/bad; cp "/dist/$NAME.tar.gz" /tmp/release/; cp "/dist/$NAME.tar.gz" /tmp/bad/
    (cd /tmp/release && sha256sum "$NAME.tar.gz" >SHA256SUMS); printf "%064d  %s\n" 0 "$NAME.tar.gz" >/tmp/bad/SHA256SUMS
    chmod -R a+rX /tmp/release /tmp/bad; useradd -m tester; mkdir -p /etc/sudoers.d; echo "tester ALL=(ALL) NOPASSWD:ALL" >/etc/sudoers.d/tester'
  for image in ubuntu:24.04 debian:13 fedora:44 opensuse/leap:16.0 archlinux:latest; do
    [ "$image" != archlinux:latest ] || [ "$ARCH" = x86_64 ] || continue
    in_container "the installer" "$image" "
      if command -v apt-get >/dev/null; then export DEBIAN_FRONTEND=noninteractive; apt-get update -qq; apt-get install -y -qq --no-install-recommends sudo bsdutils >/dev/null 2>&1; fi
      if command -v dnf >/dev/null; then dnf install -y -q sudo diffutils util-linux-script tar gzip gawk >/dev/null 2>&1; fi
      if command -v zypper >/dev/null; then zypper -n -q install sudo diffutils util-linux tar gzip gawk >/dev/null 2>&1; fi
      if command -v pacman >/dev/null; then pacman -Syu --noconfirm sudo diffutils >/dev/null 2>&1; fi
      $setup
      cat >/tmp/as-user.sh <<'END'
$AS_USER
END
      su tester -s /bin/sh -c \"NAME='\$NAME' VERSION='\$VERSION' ARCH='\$ARCH' HOME=/home/tester sh /tmp/as-user.sh\"
      # As root it goes where the login screen may use it.
      sh /dist/install.sh --archive /tmp/release/\$NAME.tar.gz --no-deps </dev/null >/tmp/said; test -x /usr/local/bin/auri; test -f /usr/local/lib/systemd/user/auri.service
      # Taken away, it leaves no login screen that starts it.
      mkdir -p /etc/systemd/user; echo 'ExecStart=\"/usr/local/bin/auri\" --secure' >/etc/systemd/user/auri-login-screen.service
      sh /dist/install.sh --uninstall </dev/null >/tmp/said; absent /usr/local/bin/auri /etc/systemd/user/auri-login-screen.service
      $KEY_HELPER"
  done
  for image in ubuntu:22.04 alpine:latest; do
    in_container "the installer refusing" "$image" '
      if sh /dist/install.sh --archive "/dist/$NAME.tar.gz" --yes </dev/null >/tmp/said 2>&1; then echo "installed where it cannot run"; exit 1; fi
      cat /tmp/said; grep -q "GNU C library 2.39" /tmp/said; absent /usr/local/bin/auri'
  done
}

for what in "$@"; do
  case "$what" in deb|rpm|arch|installer) "test_$what" ;; *) fail "$what is none of deb, rpm, arch, installer" ;; esac
done
echo "== everything passed for $NAME"
