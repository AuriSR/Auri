#!/usr/bin/env bash
# Install what the workflows need on their Ubuntu 24.04 machines, by what for:
#
#   scripts/ci-packages.sh build|test|java|package...
#
# For these machines only: it calls sudo without asking.
set -euo pipefail
[ "${CI:-}" = true ] || { echo "$0: this is for the machines of the workflows; docs/developer/getting-started.md says what to install" >&2; exit 1; }
packages=()
for what in "$@"; do
  case "$what" in
    build) packages+=(build-essential pkg-config libgtk-4-dev libasound2-dev libxkbcommon-dev libespeak-ng-dev) ;;
    # Xvfb: the tests of the interface have a display of their own.
    test) packages+=(xvfb espeak-ng liblouis-data dbus shellcheck) ;;
    java) packages+=(default-jdk-headless) ;;
    package) packages+=(dpkg-dev binutils rpm) ;;
    *) echo "$0: $what is none of build, test, java, package" >&2; exit 2 ;;
  esac
done
options=(-o Acquire::Retries=3 -o Acquire::http::Timeout=30 -o Acquire::https::Timeout=30)
sudo apt-get "${options[@]}" update
sudo apt-get "${options[@]}" install -y --no-install-recommends "${packages[@]}"
