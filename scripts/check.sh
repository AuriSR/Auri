#!/usr/bin/env bash
# Everything a change is measured by before it is merged, but the end-to-end
# scenarios (e2e/run.sh). The checks on GitHub run the same script.
#
#   scripts/check.sh            all of it
#   scripts/check.sh quick      what needs nothing built: versions, documents, shell scripts, format
#
# It runs at the lowest priority with half of the processors, so that the
# computer can be used meanwhile. JOBS=N says how many instead.
set -euo pipefail
cd "$(dirname "$0")/.."
WHAT="${1:-all}"; case "$WHAT" in all|quick) ;; *) echo "usage: $0 [quick]" >&2; exit 2;; esac
renice -n 15 $$ > /dev/null 2>&1 || true
HALF=$(( ($(nproc) + 1) / 2 )); export CARGO_BUILD_JOBS="${JOBS:-$HALF}" RUST_TEST_THREADS="${JOBS:-$HALF}"

step() { echo "== $1"; shift; "$@"; }

# The tree is not formatted throughout, so only the files a branch adds are held to it.
new_files_are_formatted() {
  local base files
  base="$(git merge-base HEAD origin/main 2>/dev/null || git merge-base HEAD main 2>/dev/null || true)"
  [ -n "$base" ] || { echo "no main to compare with"; return 0; }
  mapfile -t files < <({ git diff --name-only --diff-filter=A "$base"; git ls-files --others --exclude-standard; } | grep '\.rs$' | sort -u)
  [ ${#files[@]} -gt 0 ] || { echo "no new Rust files"; return 0; }
  # Through standard input: named, a file is formatted with the modules it names, which may be old ones.
  local file bad=0
  for file in "${files[@]}"; do
    rustfmt --edition 2021 --config-path rustfmt.toml --check < "$file" > /dev/null || { echo "$file is not formatted: rustfmt --edition 2021 --config-path rustfmt.toml $file"; bad=1; }
  done
  return $bad
}
shell_scripts() {
  if ! command -v shellcheck > /dev/null; then echo "shellcheck is not installed: skipped"; return 0; fi
  shellcheck --severity=warning packaging/install.sh scripts/*.sh packaging/deb/inputd.p*
  shellcheck --severity=error --shell=bash e2e/*.sh e2e/scenarios/*.sh e2e/harness/*.sh wine/build.sh java/build.sh eloquence/build.sh
}

step "version and changelog" python3 -I scripts/version.py check
step "documentation" python3 -I scripts/check-docs.py
step "shell scripts" shell_scripts
step "format of new files" new_files_are_formatted
[ "$WHAT" = all ] || exit 0
step "Clippy" cargo clippy --locked --workspace --all-targets -- -D warnings
step "tests" cargo test --locked --workspace --quiet
echo "== everything passed"
