#!/usr/bin/env bash
# Release a version of Auri. Everything after the tag is done on GitHub, by
# .github/workflows/release.yml: it builds, packs, tests and publishes.
#
#   scripts/release.sh X.Y.Z [--skip-checks] [--yes]
#       From main, clean and the same as on GitHub: raise the version, run the
#       checks, show the text of the release, ask, commit, tag vX.Y.Z and push
#       both together. Then follow the workflow until it ends.
#   scripts/release.sh --dry-run [BRANCH]
#       Have the workflow build and test everything on a branch that is on
#       GitHub, and publish nothing.
#
# It prints a line when something changes and never draws over one.
set -euo pipefail
cd "$(dirname "$0")/.."
REPO="${AURI_GITHUB_REPO:-whoknowsla/Auri}"; WORKFLOW=release.yml
fail() { echo "release: $*" >&2; exit 1; }
usage() { sed -n '2,14s/^# \{0,1\}//p' "$0"; }

VERSION=''; DRY=0; CHECKS=1; YES=0; BRANCH=''
while [ $# -gt 0 ]; do
  case "$1" in
    --dry-run) DRY=1; if [ -n "${2:-}" ] && [ "${2#-}" = "$2" ]; then BRANCH="$2"; shift; fi ;;
    --skip-checks) CHECKS=0 ;;
    --yes|-y) YES=1 ;;
    -h|--help) usage; exit 0 ;;
    -*) fail "unknown option $1; see --help" ;;
    *) VERSION="${1#v}" ;;
  esac
  shift
done

# The newest run of the workflow on a branch or tag, once it is there.
run_on() { # ref since
  local run=''
  for _ in $(seq 24); do
    run="$(gh run list --repo "$REPO" --workflow "$WORKFLOW" --branch "$1" --limit 5 --json databaseId,createdAt \
      --jq "[.[] | select(.createdAt >= \"$2\")] | first | .databaseId // empty")"
    [ -z "$run" ] || { echo "$run"; return; }
    sleep 5
  done
  fail "the workflow did not start: https://github.com/$REPO/actions/workflows/$WORKFLOW"
}
follow() { # run
  local last='' state failed=0
  echo "Following https://github.com/$REPO/actions/runs/$1"
  while :; do
    state="$(gh run view "$1" --repo "$REPO" --json status,conclusion,jobs --jq '.status + " " + .conclusion + "|" + ([.jobs[] | select(.status == "completed") | .name + ": " + .conclusion] | sort | join(", "))')" || {
      failed=$((failed + 1)); [ $failed -lt 20 ] || fail "GitHub does not answer. Look at the run there."
      sleep 30; continue
    }
    failed=0
    if [ "$state" != "$last" ]; then echo "${state#*|}"; last="$state"; fi
    case "$state" in
      "completed success|"*) echo "The workflow succeeded."; return 0 ;;
      "completed "*) echo "The workflow failed. What failed: gh run view $1 --repo $REPO --log-failed"; return 1 ;;
    esac
    sleep 30
  done
}

command -v gh > /dev/null || fail "gh, GitHub's command line tool, is needed"
# A little before now: the clock here may be ahead of GitHub's.
NOW="$(date -u -d '-30 seconds' +%Y-%m-%dT%H:%M:%SZ)"
if [ $DRY = 1 ]; then
  BRANCH="${BRANCH:-$(git rev-parse --abbrev-ref HEAD)}"
  gh workflow run "$WORKFLOW" --repo "$REPO" --ref "$BRANCH"
  RUN="$(run_on "$BRANCH" "$NOW")"; follow "$RUN"; exit
fi

[ -n "$VERSION" ] || { usage; exit 2; }
TAG="v$VERSION"
[ "$(git rev-parse --abbrev-ref HEAD)" = main ] || fail "releases are made from main; check it out first"
[ -z "$(git status --porcelain)" ] || fail "there are changes that are not committed"
git fetch --quiet --tags origin main
[ "$(git rev-parse HEAD)" = "$(git rev-parse origin/main)" ] || fail "main here is not main on GitHub; pull or push first"
! git rev-parse -q --verify "refs/tags/$TAG" > /dev/null || fail "$TAG exists already"

# What version.py writes.
FILES=(Cargo.toml Cargo.lock CHANGELOG.md crates/auri/src/addon_sdk_cargo.toml e2e/fixtures/addon_greeter/Cargo.lock)
undo() { git checkout --quiet -- "${FILES[@]}"; echo "Nothing was released; the files are as they were."; }
trap undo EXIT
python3 -I scripts/version.py bump "$VERSION"
[ $CHECKS = 0 ] || scripts/check.sh
NOTES="$(mktemp)"; python3 -I scripts/version.py check --tag "$TAG" --notes "$NOTES"
printf '\nThe text of the release:\n\n'; cat "$NOTES"; rm -f "$NOTES"; echo
if [ $YES = 0 ]; then
  read -r -p "Commit, tag $TAG and push both, which publishes the release? Type y for yes: " answer
  case "$answer" in [Yy]*) ;; *) exit 1 ;; esac
fi
git commit --quiet -m "chore(release): $VERSION" -- "${FILES[@]}"
trap - EXIT
git tag -a "$TAG" -m "Auri $VERSION"
# Together or not at all, so that a tag is never without its commit on main.
git push --quiet --atomic origin main "$TAG" || fail "nothing was pushed. The commit and the tag $TAG are here; push them again, or take them back with: git tag -d $TAG && git reset --hard HEAD~1"
echo "Pushed main and $TAG."
RUN="$(run_on "$TAG" "$NOW")"; follow "$RUN"
echo "Published: https://github.com/$REPO/releases/tag/$TAG"
