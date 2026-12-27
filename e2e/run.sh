#!/usr/bin/env bash
# End-to-end scenarios: Auri with real applications in isolated sessions, what
# it says compared with golden transcripts. Never touches the user's session.
#
#   e2e/run.sh                     the groups that need nothing special
#   e2e/run.sh web gtk3 'tui_*'    only these groups, scenarios or patterns
#   e2e/run.sh --all               every group, those of $EXTRA as well
#   e2e/run.sh --list              the groups and the scenarios in them
#   e2e/run.sh --bless NAME...     write the golden transcripts from this run
#   e2e/run.sh --jobs N            N scenarios at a time (else a quarter of the threads, 4 at most)
#
# AURI_BIN names another build of Auri; for Firefox it must lie inside the
# repository. The scenarios are in e2e/scenarios/, one file for each group.
set -u
E="$(cd "$(dirname "$0")" && pwd)"; R="$(cd "$E/.." && pwd)"; cd "$R" || exit 2
# Groups that need a container, another system's programs or a compositor: run when named, or with --all.
EXTRA="firefox java wayland wine"

usage() { sed -n '2,/^set -u$/{/^set -u$/d;s/^# \{0,1\}//;p}' "$0"; }
threads="$(nproc)"; JOBS=$((threads / 4)); [ "$JOBS" -gt 4 ] && JOBS=4; [ "$JOBS" -lt 1 ] && JOBS=1
ALL=0; LIST=0; export BLESS="${BLESS:-0}"; WANTED=()
arguments=("$@")
while [ $# -gt 0 ]; do case "$1" in
  --all) ALL=1;; --list) LIST=1;; --bless) BLESS=1;;
  --jobs) JOBS="${2:?--jobs needs a number}"; shift;;
  --help|-h) usage; exit 0;;
  -*) echo "no such option: $1 (e2e/run.sh --help)" >&2; exit 2;;
  *) WANTED+=("$1");;
esac; shift; done

# Half of the computer at most, and whatever else runs on it goes first: the
# applications of a scenario draw without a graphics card and would take all of it.
if [ "$LIST" = 0 ] && [ -z "${AURI_E2E_LIMITED:-}" ]; then
  export AURI_E2E_LIMITED=1
  limits=(--user --scope --quiet --collect -p CPUWeight=20 -p "CPUQuota=$((threads * 50))%")
  if command -v systemd-run >/dev/null && systemd-run "${limits[@]}" true 2>/dev/null; then
    exec systemd-run "${limits[@]}" nice -n 10 "$0" "${arguments[@]}"
  fi
  exec nice -n 15 "$0" "${arguments[@]}"
fi

. e2e/lib.sh
declare -A COMMAND GROUP_OF ALONE; NAMES=()
for file in e2e/scenarios/*.sh; do
  GROUP="$(basename "$file" .sh)"; . "$file"
done

chosen() { # name
  local w group="${GROUP_OF[$1]}"
  if [ "${#WANTED[@]}" = 0 ]; then
    [ "$ALL" = 1 ] && return 0
    case " $EXTRA " in *" $group "*) return 1;; *) return 0;; esac
  fi
  for w in "${WANTED[@]}"; do
    # shellcheck disable=SC2254 # a pattern is meant
    case "$1" in $w) return 0;; esac
    [ "$group" = "$w" ] && return 0
  done
  return 1
}
for w in "${WANTED[@]}"; do
  found=0; for n in "${NAMES[@]}"; do case "$n" in $w) found=1; break;; esac; [ "${GROUP_OF[$n]}" = "$w" ] && { found=1; break; }; done
  [ "$found" = 1 ] || { echo "no group or scenario is named $w (e2e/run.sh --list)" >&2; exit 2; }
done
if [ "$LIST" = 1 ]; then
  for g in $(printf '%s\n' "${GROUP_OF[@]}" | sort -u); do
    names=(); for n in "${NAMES[@]}"; do [ "${GROUP_OF[$n]}" = "$g" ] && names+=("$n"); done
    case " $EXTRA " in *" $g "*) when=", when named or with --all";; *) when="";; esac
    echo "$g (${#names[@]}$when):"; printf '  %s\n' "${names[@]}"
  done
  exit 0
fi

[ -x "$AURI" ] || { echo "build first: cargo build --release (no $AURI)" >&2; exit 2; }
mkdir -p e2e/results; rm -f e2e/results/*.built
# A run of everything starts from nothing; one of a few leaves the others' files where they are.
[ "${#WANTED[@]}" = 0 ] && rm -rf e2e/results/*

# In a shell of its own: what one scenario exports, such as its configuration, is not there for the next.
run_one() ( # name
  CURRENT="$1"
  rm -rf "e2e/results/$1".* "e2e/results/$1"_{peer,cells,place,gamma,frames}.transcript
  mkdir -p "e2e/results/$1.d"
  eval "${COMMAND[$1]}" > "e2e/results/$1.verdict" 2> "e2e/results/$1.errors"
  [ -s "e2e/results/$1.verdict" ] || echo "FAIL  $1 came to no verdict (e2e/results/$1.errors)" > "e2e/results/$1.verdict"
)
failed() { grep -q '^FAIL' "e2e/results/$1.verdict"; }

RUN=(); for n in "${NAMES[@]}"; do chosen "$n" && RUN+=("$n"); done
began="$SECONDS"; running=0
# What measures time runs with nothing beside it, first.
for n in "${RUN[@]}"; do [ -n "${ALONE[$n]:-}" ] && { run_one "$n"; cat "e2e/results/$n.verdict"; }; done
for n in "${RUN[@]}"; do
  [ -n "${ALONE[$n]:-}" ] && continue
  if [ "$running" -ge "$JOBS" ]; then wait -n; running=$((running - 1)); fi
  { run_one "$n"; failed "$n" || cat "e2e/results/$n.verdict"; } & running=$((running + 1))
done
wait
# Other scenarios beside it can make an application late: what failed is run again alone. It is
# told when only that helped, for one that keeps needing it depends on timing and is to be repaired.
AGAIN=()
for n in "${RUN[@]}"; do
  failed "$n" || continue
  if [ -z "${ALONE[$n]:-}" ] && [ "${#RUN[@]}" -gt 1 ] && [ "$BLESS" = 0 ]; then
    cp "e2e/results/$n.verdict" "e2e/results/.first"; run_one "$n"
    failed "$n" || { AGAIN+=("$n"); cp e2e/results/.first "e2e/results/$n.first-verdict"; }
  fi
  cat "e2e/results/$n.verdict"
done
rm -f e2e/results/.first

{
  # The password that the fixtures hold and the scenarios type must be nowhere.
  leaked="$(grep -rIl hunter2 e2e/results 2>/dev/null | tr '\n' ' ')"
  [ -z "$leaked" ] && ok "the fixtures' password is in no transcript, log or statistics" || bad "the fixtures' password is in $leaked"
  left="$(find /tmp -maxdepth 1 -name 'auri-e2e.*' -user "$(id -u)" -newer e2e/lib.sh 2>/dev/null | wc -l)"
  [ "$left" = 0 ] && ok "no session left its directory in /tmp" || bad "$left session directories are left in /tmp"
} | tee e2e/results/.after
count() { local n files=(e2e/results/.after); for n in "${RUN[@]}"; do files+=("e2e/results/$n.verdict"); done; cat "${files[@]}" | grep -c "^$1"; }
FAILED="$(count FAIL)"
echo
echo "${#RUN[@]} scenarios in $((SECONDS - began)) seconds: $(count PASS) checks passed, $FAILED failed, $(count SKIP) skipped"
[ "${#AGAIN[@]}" -gt 0 ] && echo "passed only when run again alone: ${AGAIN[*]}"
[ "$FAILED" = 0 ]
