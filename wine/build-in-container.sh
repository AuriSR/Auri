#!/usr/bin/env bash
# Build Auri's programs for Wine with Docker, where MinGW-w64 and Wine's
# development files are missing or too old: Ubuntu 24.04's are. Uses Arch
# Linux as it was on one day, so that every release is made with the same
# compilers; raise SNAPSHOT to take newer ones.
# usage: wine/build-in-container.sh [output directory]
set -euo pipefail
SNAPSHOT="${SNAPSHOT:-2026/12/20}"
W="$(cd "$(dirname "$0")" && pwd)"
OUT="${1:-$W/../target/wine}"; mkdir -p "$OUT"; OUT="$(cd "$OUT" && pwd)"
docker run --rm -v "$W:/wine:ro" -v "$OUT:/out" -e "SNAPSHOT=$SNAPSHOT" -e "OWNER=$(id -u):$(id -g)" archlinux:latest bash -euc '
  echo "Server=https://archive.archlinux.org/repos/$SNAPSHOT/\$repo/os/\$arch" > /etc/pacman.d/mirrorlist
  # The archive is slow at times. What has come is kept, so another try goes on from there.
  for try in 1 2 3; do
    ! pacman -Syyuu --noconfirm --noprogressbar --disable-download-timeout --needed mingw-w64-gcc wine > /tmp/log 2>&1 || break
    tail -n 20 /tmp/log; [ "$try" -lt 3 ] || exit 1; sleep 20
  done
  /wine/build.sh /out
  chown -R "$OWNER" /out'
