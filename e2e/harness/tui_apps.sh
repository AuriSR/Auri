#!/usr/bin/env bash
# The programs the terminal scenarios drive (Vim, Neovim, htop, btop, lazygit,
# Yazi, Ranger, Midnight Commander, tmux), fetched once as the distribution's
# own packages and unpacked under ~/.cache/auri-e2e/tui: nothing is installed
# on the machine and no root is needed. Only a package with the checksum the
# distribution's list gives is unpacked. Prints the directory; `tui_env.sh`
# there sets the environment the programs need to run from it.
# usage: tui_apps.sh [package...]
set -euo pipefail
DEST="${AURI_TUI_APPS:-${REAL_HOME:-$HOME}/.cache/auri-e2e/tui}"
PACKAGES=("$@")
[ ${#PACKAGES[@]} -gt 0 ] || PACKAGES=(vim neovim htop btop lazygit yazi ranger mc tmux)
mkdir -p "$DEST/packages" "$DEST/root"
pacman -Sp --print-format '%l %h %n' "${PACKAGES[@]}" | while read -r url sum name; do
  file="$DEST/packages/${url##*/}"
  [ ! -s "$file.done" ] || continue
  case "$url" in
    # One the machine has already fetched.
    file://*) cp "${url#file://}" "$file" ;;
    # The machine's list of packages may be older than its mirror: the
    # distribution's archive keeps every version.
    *) curl -fsSL --retry 3 -o "$file" "$url" 2>/dev/null \
      || curl -fsSL --retry 3 -o "$file" "https://archive.archlinux.org/packages/${name:0:1}/$name/${url##*/}" ;;
  esac
  echo "$sum  $file" | sha256sum --check --quiet >&2 || { rm -f "$file"; echo "$0: $name is not what the distribution's list says" >&2; exit 1; }
  bsdtar -xf "$file" -C "$DEST/root" --exclude .PKGINFO --exclude .MTREE --exclude .BUILDINFO --exclude .INSTALL
  rm -f "$file"
  echo unpacked > "$file.done"
done
# Programs that look for their files where a package puts them are started
# through a launcher that says where they are instead.
mkdir -p "$DEST/bin"
launcher() { printf '#!/bin/sh\n%s\n' "$2" > "$DEST/bin/$1"; chmod +x "$DEST/bin/$1"; }
R="$DEST/root"
if [ -x "$R/usr/bin/vim" ]; then
  launcher vim "VIM=$R/usr/share/vim VIMRUNTIME=\$(echo $R/usr/share/vim/vim*) exec $R/usr/bin/vim \"\$@\""
fi
if [ -x "$R/usr/bin/nvim" ]; then
  # Its Lua library is loaded by its full path: that one directory is put where it is looked for.
  launcher nvim "VIMRUNTIME=$R/usr/share/nvim/runtime exec bwrap --dev-bind / / --ro-bind $R/usr/lib/lua/5.1 /usr/lib/lua/5.1 $R/usr/bin/nvim \"\$@\""
fi
if [ -x "$R/usr/bin/mc" ]; then
  # Its skins and help are looked for under /usr/share: the unpacked ones are laid over it.
  launcher mc "MC_DATADIR=$R/etc/mc exec bwrap --dev-bind / / --overlay-src /usr/share --overlay-src $R/usr/share --ro-overlay /usr/share $R/usr/bin/mc \"\$@\""
fi
cat > "$DEST/tui_env.sh" <<ENV
# Sourced by the terminal scenarios: the unpacked programs before the machine's.
export PATH="$DEST/bin:$DEST/root/usr/bin:\$PATH"
export LD_LIBRARY_PATH="$DEST/root/usr/lib\${LD_LIBRARY_PATH:+:\$LD_LIBRARY_PATH}"
export PYTHONPATH="\$(echo $DEST/root/usr/lib/python3*/site-packages)\${PYTHONPATH:+:\$PYTHONPATH}"
ENV
echo "$DEST"
