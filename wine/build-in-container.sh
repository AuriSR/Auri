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
  pacman -Syyuu --noconfirm --noprogressbar --needed mingw-w64-gcc wine > /tmp/log 2>&1 || { tail -n 20 /tmp/log; exit 1; }
  /wine/build.sh /out
  chown -R "$OWNER" /out'
