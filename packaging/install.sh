#!/bin/sh
# Auri's installer. Run it with:
#
#   curl -fsSL https://github.com/whoknowsla/Auri/releases/latest/download/install.sh | sh
#
# or, to pass options:
#
#   curl -fsSL https://github.com/whoknowsla/Auri/releases/latest/download/install.sh | sh -s -- --help
#
# It downloads the newest release for this machine, checks it against the
# release's SHA256SUMS, installs Auri under ~/.local (or /usr/local when run
# as root), and offers to install what Auri needs with the distribution's
# package manager. It finds out whether the session is one of Wayland or of X11.
# In a Wayland session it installs what Auri's keys and the clipboard need there
# too, which takes root once: the password is asked for then. Auri tells of newer
# versions and installs them with this script; running it again does the same.
# --uninstall removes it and keeps the settings.
#
# Everything it prints is plain text, one sentence a line, and nothing is
# drawn over itself: the person who runs it hears it.
#
# The whole script is one function called on its last line, so a download cut
# short runs nothing, and no command it starts can read the rest of the script
# from standard input.
set -eu

main() {
    repository=whoknowsla/Auri
    helper=/usr/local/bin/auri-inputd
    prefix='' version='' mode=install assume_yes=false check_deps=true archive='' key_helper=ask
    while [ "$#" -gt 0 ]; do
        case "$1" in
            --prefix) need_value "$@"; prefix=$2; shift 2 ;;
            --prefix=*) prefix=${1#*=}; shift ;;
            --version) need_value "$@"; version=${2#v}; shift 2 ;;
            --version=*) version=${1#*=}; version=${version#v}; shift ;;
            --archive) need_value "$@"; archive=$2; shift 2 ;;
            --archive=*) archive=${1#*=}; shift ;;
            --build) mode=build; shift ;;
            --uninstall) mode=uninstall; shift ;;
            --key-helper) key_helper=yes; shift ;;
            --no-key-helper) key_helper=no; shift ;;
            --yes | -y) assume_yes=true; shift ;;
            --no-deps) check_deps=false; shift ;;
            -h | --help) usage; return 0 ;;
            *) fail "unknown option '$1'. Run it with --help to see the options." ;;
        esac
    done

    umask 022
    if [ -z "$prefix" ]; then
        if [ "$(id -u)" -eq 0 ]; then
            prefix=/usr/local
        else
            [ -n "${HOME:-}" ] || fail "HOME is not set, so there is no ~/.local to install into. Choose a place with --prefix."
            prefix=$HOME/.local
        fi
    fi
    case "$prefix" in /*) ;; *) prefix=$(pwd)/$prefix ;; esac
    # It goes into a desktop entry and a service unit as it is.
    case "$prefix" in *[!A-Za-z0-9._/+@-]*) fail "$prefix cannot be used: only letters, digits and the characters . _ / + @ - may be in the path." ;; esac
    # systemd reads the units of a user in their configuration folder, those for every user under the prefix.
    if [ "$(id -u)" -eq 0 ]; then units=$prefix/lib/systemd/user; else units=${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user; fi
    family=$(detect_family)

    case "$mode" in
        uninstall) uninstall ;;
        build) install_build "$0" ;;
        install) install_release ;;
    esac
}

usage() {
    cat <<'END'
Installs Auri, a screen reader for Linux.

Usage: install.sh [options]

Options:
  --prefix DIR      Install under DIR. The default is ~/.local, or /usr/local
                    when run as root, which the login screen needs.
  --version X       Install version X instead of the newest.
  --yes             Do everything it would ask about without asking.
  --key-helper      Install the key helper, which Auri's keys need in a
                    Wayland session, also when this is another session. In a
                    Wayland session it is installed without this option.
  --no-key-helper   Do not install the key helper.
  --no-deps         Do not check or install the packages Auri needs.
  --uninstall       Remove Auri. Your settings are kept.
  --archive FILE    Install from a release archive already downloaded.
  --build           Install what was built in this checkout of the source.
  --help            Print this help.

Running it again updates Auri to the newest version.
END
}

say() {
    printf '%s\n' "$*"
}

fail() {
    printf 'Auri installer: %s\n' "$*" >&2
    exit 1
}

need_value() {
    [ "$#" -ge 2 ] || fail "$1 needs a value."
}

# Asks a yes or no question on the terminal, even when the script itself
# arrives on standard input. Answers 0 for yes, also with --yes, 1 for no, and
# 2 when there is no terminal to ask on. An empty answer is yes.
ask() {
    [ "$assume_yes" = false ] || return 0
    # In a subshell, and with a regular command: a failed redirection on a
    # special built-in such as : would end the whole script.
    if ! (true </dev/tty) 2>/dev/null; then
        return 2
    fi
    printf '%s Type y for yes or n for no, then Enter. Enter alone means yes: ' "$1" >/dev/tty
    read -r answer </dev/tty || answer=n
    case "$answer" in
        '' | [Yy]*) return 0 ;;
        *) return 1 ;;
    esac
}

# The distribution's package manager, from /etc/os-release.
detect_family() {
    ids=''
    if [ -r /etc/os-release ]; then
        # shellcheck disable=SC1091 # the running system's own file
        ids=$(. /etc/os-release && printf '%s %s' "${ID:-}" "${ID_LIKE:-}")
    fi
    # A system that is replaced as a whole, such as Fedora Silverblue: packages are layered on it.
    if [ -e /run/ostree-booted ]; then echo ostree; return; fi
    case " $ids " in
        *' debian '* | *' ubuntu '*) echo apt ;;
        *' fedora '* | *' rhel '* | *' centos '*) echo dnf ;;
        *' arch '* | *' archlinux '*) echo pacman ;;
        *suse*) echo zypper ;;
        *) echo unknown ;;
    esac
}

required_packages() {
    case "$family" in
        apt) echo 'libgtk-4-1 libasound2t64 libxkbcommon0 at-spi2-core speech-dispatcher speech-dispatcher-espeak-ng espeak-ng libespeak-ng1' ;;
        dnf | ostree) echo 'gtk4 alsa-lib libxkbcommon at-spi2-core speech-dispatcher speech-dispatcher-espeak-ng espeak-ng' ;;
        pacman) echo 'gtk4 alsa-lib libxkbcommon at-spi2-core speech-dispatcher espeak-ng' ;;
        zypper) echo 'libgtk-4-1 libasound2 libxkbcommon0 at-spi2-core speech-dispatcher speech-dispatcher-module-espeak espeak-ng libespeak-ng1' ;;
    esac
}

# What the key helper needs: the service that says who may use it.
helper_packages() {
    case "$family" in
        apt) echo polkitd ;;
        *) echo polkit ;;
    esac
}

# What Auri puts text on the clipboard with, and reads it, in a Wayland session.
wayland_packages() {
    echo wl-clipboard
}

optional_packages() {
    case "$family" in
        apt | zypper) echo 'brltty liblouis-data tesseract-ocr' ;;
        pacman) echo 'brltty liblouis tesseract' ;;
        *) echo 'brltty liblouis-tables tesseract' ;;
    esac
}

is_installed() {
    case "$family" in
        apt) [ "$(dpkg-query -W -f='${db:Status-Status}' "$1" 2>/dev/null)" = installed ] ;;
        dnf | zypper | ostree) rpm -q --whatprovides "$1" >/dev/null 2>&1 ;;
        pacman) pacman -Q "$1" >/dev/null 2>&1 ;;
        *) return 1 ;;
    esac
}

missing_from() {
    missing=''
    for package in $1; do
        is_installed "$package" || missing="$missing $package"
    done
    printf '%s' "${missing# }"
}

# The command that installs packages, as the user would type it.
install_command() {
    as_root=''
    [ "$(id -u)" -eq 0 ] || as_root='sudo '
    case "$family" in
        apt) printf '%sapt-get install -y %s' "$as_root" "$1" ;;
        dnf) printf '%sdnf install -y %s' "$as_root" "$1" ;;
        pacman) printf '%spacman -S --needed --noconfirm %s' "$as_root" "$1" ;;
        zypper) printf '%szypper --non-interactive install %s' "$as_root" "$1" ;;
        ostree) printf 'rpm-ostree install %s' "$1" ;;
    esac
}

# Runs a command with its output passed through a pipe, so that no package
# manager draws a progress bar over the same line again and again, which a
# screen reader would read each time. Answers the command's own exit status.
through_pipe() {
    status_file=$(mktemp)
    {
        status=0
        "$@" </dev/null 2>&1 || status=$?
        echo "$status" >"$status_file"
    } | cat
    status=$(cat "$status_file")
    rm -f "$status_file"
    return "${status:-1}"
}

# How to become root: nothing for root, else sudo or doas. The password is
# asked for here, on the terminal, before any output goes through a pipe.
become_root() {
    if [ "$(id -u)" -eq 0 ]; then
        elevate=''
    elif command -v sudo >/dev/null 2>&1; then
        elevate=sudo
    elif command -v doas >/dev/null 2>&1; then
        elevate=doas
    else
        say "This needs root, and neither sudo nor doas is installed."
        return 1
    fi
    [ -z "$elevate" ] || $elevate true </dev/null
}

run_install_command() {
    say "Running: $(install_command "$1")"
    become_root || return 1
    # shellcheck disable=SC2086 # one argument per package name, and none for an empty $elevate
    if [ "$family" = apt ]; then
        through_pipe $elevate apt-get -q update || return 1
    fi
    # shellcheck disable=SC2086
    case "$family" in
        apt) through_pipe $elevate env DEBIAN_FRONTEND=noninteractive apt-get -q -y -o Dpkg::Use-Pty=0 install $1 ;;
        dnf) through_pipe $elevate dnf -y install $1 ;;
        pacman) through_pipe $elevate pacman -S --needed --noconfirm --noprogressbar $1 ;;
        zypper) through_pipe $elevate zypper --non-interactive install $1 ;;
        *) return 1 ;;
    esac
}

# The packages Auri cannot do without. Asked about, never installed unasked.
ensure_dependencies() {
    [ "$check_deps" = true ] || return 0
    if [ "$family" = unknown ]; then
        say "The installer does not know this distribution, so it cannot check what Auri needs."
        say "Auri needs GTK 4.14 or newer, ALSA, libxkbcommon, at-spi2-core, Speech Dispatcher and eSpeak NG."
        return 0
    fi
    missing=$(missing_from "$(required_packages)")
    [ -n "$missing" ] || return 0
    say "Auri needs these packages, which are not installed: $missing."
    if [ "$family" = ostree ]; then
        fail "this system is updated as a whole, so install them yourself with: $(install_command "$missing"). Restart, then run the installer again."
    fi
    status=0
    ask "Install them now?" || status=$?
    case "$status" in
        0) run_install_command "$missing" || fail "the package manager could not install: $missing. Auri cannot run without them." ;;
        1) fail "Auri cannot run without them. Install them with: $(install_command "$missing")" ;;
        *) fail "there is no terminal to ask whether to install them. Install them with: $(install_command "$missing"), or run the installer again with --yes." ;;
    esac
}

fetch() {
    if command -v curl >/dev/null 2>&1; then
        curl --fail --silent --show-error --location --proto '=https' --proto-redir '=https' \
            --retry 3 --output "$2" "$1"
    elif command -v wget >/dev/null 2>&1; then
        wget --quiet --https-only --tries=3 --output-document="$2" "$1"
    else
        fail "downloading needs curl or wget, and neither is installed."
    fi
}

newest_version() {
    command -v curl >/dev/null 2>&1 || fail "finding the newest version needs curl. Install curl, or name a version with --version."
    url=$(curl --fail --silent --show-error --location --proto '=https' --output /dev/null \
        --write-out '%{url_effective}' "https://github.com/$repository/releases/latest") ||
        fail "could not reach GitHub to find the newest version."
    case "$url" in
        */tag/v*) printf '%s' "${url##*/tag/v}" ;;
        *) fail "GitHub did not name a newest release." ;;
    esac
}

# Checks FILE against the SHA256SUMS beside it. Refuses on a mismatch, and for
# a download also when there is nothing to check it against.
verify() {
    file=$1 name_of=$(basename -- "$1") sums=$(dirname -- "$1")/SHA256SUMS required=$2
    if [ ! -f "$sums" ]; then
        [ "$required" = false ] || fail "the release has no SHA256SUMS to check the download against."
        say "There is no SHA256SUMS beside $file, so it is not checked."
        return 0
    fi
    command -v sha256sum >/dev/null 2>&1 || fail "checking the download needs sha256sum, which is not installed."
    expected=$(awk -v name="$name_of" '$2 == name || $2 == "*" name { print $1; exit }' "$sums")
    [ -n "$expected" ] || fail "SHA256SUMS does not list $name_of."
    [ "$(sha256sum "$file" | cut -d ' ' -f 1)" = "$expected" ] ||
        fail "the checksum of $name_of does not match SHA256SUMS, so it was not installed. The download may be damaged; try again."
    say "Checked $name_of against SHA256SUMS."
}

# Releases are built against the GNU C library of Ubuntu 24.04. Older ones,
# and other C libraries, cannot start them.
require_glibc() {
    found=$(getconf GNU_LIBC_VERSION 2>/dev/null | sed -n 's/^glibc //p')
    major=${found%%.*} minor=${found#*.}
    minor=${minor%%.*}
    needs="Auri needs the GNU C library 2.39 or newer, as in Debian 13, Ubuntu 24.04, Fedora 40 and openSUSE Leap 16"
    case "$major$minor" in
        '' | *[!0-9]*) fail "$needs. This system does not use it." ;;
    esac
    if [ "$major" -lt 2 ] || { [ "$major" -eq 2 ] && [ "$minor" -lt 39 ]; }; then
        fail "$needs. This system has $found."
    fi
}

machine_arch() {
    case "$(uname -m)" in
        x86_64 | amd64) echo x86_64 ;;
        aarch64 | arm64) echo aarch64 ;;
        *) fail "Auri is released for x86_64 and aarch64 processors, not $(uname -m). The developer guide says how to build it." ;;
    esac
}

# Refuses a directory other users can write to: Auri hears everything, and
# they could put a program of theirs in its place.
refuse_shared() {
    if [ -d "$1" ] && [ -n "$(find "$1" -maxdepth 0 -perm -0002 ! -perm -1000 2>/dev/null)" ]; then
        fail "$1 can be written by every user, so Auri is not installed there. Choose another place with --prefix."
    fi
}

# Whether the distribution's package manager owns a file.
package_owns() {
    { command -v dpkg-query >/dev/null 2>&1 && dpkg-query -S "$1" >/dev/null 2>&1; } ||
        { command -v rpm >/dev/null 2>&1 && rpm -qf "$1" >/dev/null 2>&1; } ||
        { command -v pacman >/dev/null 2>&1 && pacman -Qo "$1" >/dev/null 2>&1; }
}

# Leaves an Auri alone that the package manager installed.
refuse_packaged() {
    if [ -e "$prefix/bin/auri" ] && package_owns "$prefix/bin/auri"; then
        fail "Auri in $prefix was installed by the package manager. Update or remove it with the package manager, or choose another place with --prefix."
    fi
}

ready_to_write() {
    refuse_packaged
    for directory in "$prefix" "$prefix/lib" "$prefix/lib/auri" "$prefix/bin"; do
        refuse_shared "$directory"
    done
    mkdir -p "$prefix/bin" 2>/dev/null && [ -w "$prefix/bin" ] ||
        fail "cannot write to $prefix. Run it as root for a place every user shares, or choose another place with --prefix."
}

install_release() {
    [ "$(uname -s)" = Linux ] || fail "Auri runs on Linux only."
    arch=$(machine_arch)
    require_glibc
    ready_to_write
    work=$(mktemp -d)
    trap 'rm -rf "$work"' EXIT
    if [ -n "$archive" ]; then
        [ -f "$archive" ] || fail "there is no file $archive."
        name=$(basename -- "$archive" .tar.gz)
        case "$name" in
            auri-*-linux-"$arch") ;;
            auri-*-linux-*) fail "$archive is for another processor; this machine needs a linux-$arch archive." ;;
            *) fail "$archive is not a release archive of Auri." ;;
        esac
        version=${name#auri-}
        version=${version%-linux-"$arch"}
        verify "$archive" false
    else
        [ -n "$version" ] || version=$(newest_version)
        name=auri-$version-linux-$arch
        base=https://github.com/$repository/releases/download/v$version
        say "Downloading Auri $version."
        fetch "$base/SHA256SUMS" "$work/SHA256SUMS" || fail "could not download the checksums of version $version. Is it a released version?"
        fetch "$base/$name.tar.gz" "$work/$name.tar.gz" || fail "could not download $name.tar.gz."
        archive=$work/$name.tar.gz
        verify "$archive" true
    fi
    ensure_dependencies
    tar -xzf "$archive" -C "$work" --no-same-owner || fail "could not unpack $(basename -- "$archive")."
    [ -x "$work/$name/scripts/stage.sh" ] || fail "$(basename -- "$archive") does not hold Auri."
    put_in_place "$work/$name" "$work/$name/bin" installer
}

# From a checkout: this script's own, which must have been built.
install_build() {
    source=$(CDPATH='' cd -- "$(dirname -- "$1")/.." 2>/dev/null && pwd) || source=''
    [ -f "$source/Cargo.toml" ] || fail "--build works from a checkout of the source: packaging/install.sh --build."
    built=${CARGO_TARGET_DIR:-$source/target}/release
    [ -x "$built/auri" ] && [ -x "$built/auri-ui" ] || fail "Auri is not built. Build it first with: cargo build --release"
    ready_to_write
    version=$("$built/auri" --version </dev/null | sed 's/^auri //')
    # Built from the source it is not updated from the releases.
    put_in_place "$source" "$built" ''
}

# Installs from FROM, whose programs are in PROGRAMS. HOW is what Auri's own
# updates go by; with none, Auri does not update itself. Started once first, so
# that a copy that cannot start never takes the place of one that can.
put_in_place() {
    from=$1 programs=$2
    said=$("$programs/auri" --version 2>&1 </dev/null) ||
        fail "the new Auri could not start on this system, so it was not installed. It said: $said"
    before=''
    [ ! -x "$prefix/bin/auri" ] || before=$("$prefix/bin/auri" --version 2>/dev/null </dev/null | sed 's/^auri //') || true
    AURI_INSTALLED_AS=$3 AURI_BUILD=$programs UNITDIR=$units "$from/scripts/stage.sh" "" "$prefix" auri ||
        fail "Auri could not be copied to $prefix."
    refresh_desktop
    if [ -z "$before" ]; then
        say "Installed Auri $version in $prefix."
    elif [ "$before" = "$version" ]; then
        say "Installed Auri $version in $prefix again."
    else
        say "Updated Auri in $prefix from $before to $version."
    fi
    prepare_session
    what_now
}

# The kind of session the person is in: wayland, x11, or nothing where neither
# is found. The environment tells it in a terminal of that session. Under sudo,
# on a console or over ssh it does not, and DISPLAY is set in a Wayland session
# too, for old programs: the login service is asked about the person's
# sessions first, and then where the compositor has its socket.
session_kind() {
    case "${XDG_SESSION_TYPE:-}" in wayland | x11) echo "$XDG_SESSION_TYPE"; return ;; esac
    if [ -n "${WAYLAND_DISPLAY:-}" ]; then echo wayland; return; fi
    person=${SUDO_UID:-${PKEXEC_UID:-$(id -u)}}
    kinds=''
    if command -v loginctl >/dev/null 2>&1; then
        for session in $(loginctl show-user "$person" --property=Sessions --value 2>/dev/null </dev/null); do
            kinds="$kinds $(loginctl show-session "$session" --property=Type --value 2>/dev/null </dev/null || true)"
        done
    fi
    case "$kinds " in
        *' wayland '*) echo wayland; return ;;
        *' x11 '*) echo x11; return ;;
    esac
    for socket in "/run/user/$person"/wayland-[0-9]; do
        if [ -S "$socket" ]; then echo wayland; return; fi
    done
    [ -z "${DISPLAY:-}" ] || echo x11
}

# Whether the password for root can be asked for, or is not needed.
can_become_root() {
    [ "$(id -u)" -ne 0 ] && [ "$assume_yes" = false ] || return 0
    (true </dev/tty) 2>/dev/null
}

# What the session needs besides Auri itself: in a Wayland session the key
# helper and the programs for the clipboard. One that is there is brought up to date.
prepare_session() {
    session=$(session_kind)
    case "$session" in
        wayland) say "This is a Wayland session." ;;
        x11) say "This is an X11 session. Auri needs nothing else here." ;;
        *) say "No graphical session was found. For a Wayland session, Auri needs its key helper too: run the installer again in that session, or with --key-helper." ;;
    esac
    # Each by itself: the keys are not to be missing for want of the clipboard.
    if key_helper_wanted; then
        if add_packages "$(helper_packages)"; then
            install_key_helper
        else
            say "The packages the key helper needs could not be installed: $missing. $later"
        fi
    fi
    if [ "$session" = wayland ] && [ "$key_helper" != no ]; then
        add_packages "$(wayland_packages)" || say "Auri reads and sets the clipboard in this session with these packages, which could not be installed: $missing."
    fi
}

# Installs those of the packages that are missing; they are left in $missing when that fails.
add_packages() {
    missing=''
    [ "$family" != unknown ] && [ "$check_deps" = true ] || return 0
    missing=$(missing_from "$1")
    [ -n "$missing" ] || return 0
    [ "$family" != ostree ] && can_become_root || return 1
    say "Auri needs these packages here, which are not installed: $missing."
    run_install_command "$missing"
}

# Whether the key helper is to be installed or updated now. Says why, and what it is.
key_helper_wanted() {
    if [ -e /usr/bin/auri-inputd ] && package_owns /usr/bin/auri-inputd; then return 1; fi
    [ "$key_helper" != no ] && [ -x "$programs/auri-inputd" ] || return 1
    how=''
    if [ -e "$helper" ]; then
        if [ "$key_helper" = yes ] || [ ! -e /etc/systemd/system/auri-inputd.service ]; then
            # Asked for, or left half done by an installation that failed: everything is put in place, and it is turned on.
            say "Auri's key helper is there already. It is installed again and turned on."
        elif cmp -s "$programs/auri-inputd" "$helper"; then
            return 1
        else
            # One that is turned off stays so.
            how=--update
            say "Auri's key helper is installed in another version than this Auri. It is brought up to date."
        fi
    elif [ "$session" = wayland ] || [ "$key_helper" = yes ]; then
        say "In a Wayland session, Auri's keys work only with its key helper: a service of the system that takes hold of the keyboards while Auri runs. It is installed now."
        say "It never runs as root and keeps no record of what is typed. If the keyboard ever stops answering, hold both Shift keys and press Escape: the helper lets go at once."
    else
        return 1
    fi
    later="To install it later, run the installer again with --key-helper."
    if [ ! -d /run/systemd/system ]; then
        say "The key helper is a service of systemd, which does not run on this system, so it is not installed."
        return 1
    fi
    if [ "$family" = ostree ]; then
        say "On this system, install the key helper from its package: rpm-ostree install, with the auri-inputd rpm of the release."
        return 1
    fi
    if ! can_become_root; then
        say "There is no terminal to ask for your password, so the key helper is not installed. $later"
        return 1
    fi
}

install_key_helper() {
    [ "$(id -u)" -eq 0 ] || say "This needs root: you may be asked for your password."
    # shellcheck disable=SC2086 # nothing for an empty $elevate or $how
    if become_root && $elevate env PROGRAM="$programs/auri-inputd" "$from/scripts/install-auri-inputd.sh" $how </dev/null; then
        return 0
    fi
    say "The key helper could not be installed. Auri is installed and reads, but its keys do not work in a Wayland session. $later"
}

what_now() {
    if [ "$family" != unknown ] && [ "$check_deps" = true ]; then
        optional=$(missing_from "$(optional_packages)")
        [ -z "$optional" ] || say "For braille displays and text recognition, Auri uses more packages, if you want them: $(install_command "$optional")"
    fi
    start=auri
    case ":${PATH:-}:" in
        *":$prefix/bin:"*) ;;
        *) start=$prefix/bin/auri ;;
    esac
    say "Start Auri from the applications menu, or with the command: $start"
    if command -v pgrep >/dev/null 2>&1 && pgrep -u "$(id -u)" -x orca >/dev/null 2>&1; then
        say "Orca is running, and Auri does not start beside it. Turn Orca off first, on most desktops with Super+Alt+S. Then press Alt+F2, type $start and press Enter."
    fi
    say "Insert+N opens Auri's menu, with the user guide under Help. Insert+Q quits Auri."
    say "Auri tells you when there is a newer version, and installs it when you say so. To remove Auri, run this installer with --uninstall."
}

# The desktop learns, or forgets, the menu entry and what opens an add-on.
refresh_desktop() {
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database -q "$prefix/share/applications" 2>/dev/null || true
    fi
    if command -v update-mime-database >/dev/null 2>&1; then
        update-mime-database "$prefix/share/mime" 2>/dev/null || true
    fi
    [ "$(id -u)" -eq 0 ] || systemctl --user daemon-reload 2>/dev/null || true
}

uninstall() {
    refuse_packaged
    found=false
    [ ! -e "$prefix/bin/auri" ] || found=true
    [ "$(id -u)" -eq 0 ] || systemctl --user disable --now auri.service 2>/dev/null || true
    # The login screen is not to start what is not there any more.
    if [ "$(id -u)" -eq 0 ] && grep -qsF "$prefix/bin/auri" /etc/systemd/user/auri-login-screen.service /etc/lightdm/lightdm-gtk-greeter.conf.d/50-auri.conf; then
        "$prefix/bin/auri" login-screen disable </dev/null >/dev/null 2>&1 || true
    fi
    rm -f "$prefix/bin/auri" "$prefix/bin/auri-ui" "$units/auri.service" \
        "$prefix/share/applications/auri.desktop" "$prefix/share/applications/auri-addon.desktop" \
        "$prefix/share/mime/packages/auri-addon.xml"
    rm -rf "$prefix/lib/auri" "$prefix/share/licenses/auri"
    refresh_desktop
    if [ "$found" = true ]; then say "Removed Auri from $prefix."; else say "Auri was not installed in $prefix."; fi
    remove_key_helper
    [ -n "${HOME:-}" ] || return 0
    settings=${XDG_CONFIG_HOME:-$HOME/.config}
    [ ! -d "$settings/auri" ] || say "Your settings are kept in $settings/auri. Delete that folder to remove them too."
    [ ! -f "$settings/autostart/auri.desktop" ] || say "$settings/autostart/auri.desktop started Auri as you signed in. Delete it too."
}

remove_key_helper() {
    [ -e "$helper" ] && ! package_owns "$helper" || return 0
    status=0
    if [ "$key_helper" = no ]; then status=1; else ask "Remove the key helper too? It needs sudo." || status=$?; fi
    if [ "$status" -ne 0 ]; then
        say "The key helper is still installed. To remove it, run the installer again with --uninstall --yes."
        return 0
    fi
    become_root || fail "the key helper could not be removed."
    $elevate systemctl disable --now auri-inputd.service </dev/null 2>/dev/null || true
    $elevate rm -f "$helper" /etc/systemd/system/auri-inputd.service /etc/sysusers.d/auri-inputd.conf \
        /etc/modules-load.d/auri-inputd.conf /etc/udev/rules.d/60-auri-inputd.rules /usr/share/polkit-1/actions/org.auri.inputd.policy /dev/auri-uinput
    $elevate setfacl -x u:auri-inputd /dev/uinput </dev/null 2>/dev/null || true
    $elevate systemctl daemon-reload </dev/null 2>/dev/null || true
    $elevate udevadm control --reload </dev/null 2>/dev/null || true
    say "Removed the key helper. Its user, auri-inputd, is left; remove it with: sudo userdel auri-inputd"
}

main "$@"
