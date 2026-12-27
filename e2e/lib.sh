# What the files of e2e/scenarios/ are written with. Sourced by e2e/run.sh.
#
# A scenario is added with a name and the command that runs it, with variables
# before the command where it needs them:
#
#   add gtk3_widgets KEY_DELAY=0.8 widgets gtk3
#
# The command runs in a process of its own, several beside each other, so it
# writes only to files that begin with its name (e2e/results/<name>.*) and to
# its folder (e2e/results/<name>.d/). It ends with one or more verdicts, the
# lines ok, bad and skip write; most come from said, which compares what was
# said with e2e/golden/<name>.transcript.

AURI="${AURI_BIN:-$R/target/release/auri}"
FILTER='dbus-daemon\|MESA\|DRI3\|^\s*$\|portal\|xfce\|xfconf\|Terminated\|Killed\|dbus-run-session\|Gdk-Message\|libmutter'
QUIET_TOML='[presentation]
read_pages_on_load = false
'

add() { # name [VARIABLE=value...] command...
  local name="$1" line=""; shift
  while [[ "$1" =~ ^[A-Z_][A-Z_0-9]*= ]]; do line+="${1%%=*}=$(printf %q "${1#*=}") "; shift; done
  [ -z "${COMMAND[$name]:-}" ] || { echo "two scenarios are named $name" >&2; exit 2; }
  NAMES+=("$name"); GROUP_OF[$name]="$GROUP"; COMMAND[$name]="$line$(printf '%q ' "$@")"
}
add_alone() { add "$@"; ALONE[$1]=1; } # with no other scenario beside it

ok()   { echo "PASS  $1"; }
bad()  { echo "FAIL  $1"; }
skip() { echo "SKIP  $1"; }
have() { type -P "$1" >/dev/null; } # a program, not one of the functions here
# The scenario is skipped where a program it needs is not installed: needs chromium || return
needs() { local p; for p in "$@"; do have "$p" || { skip "$CURRENT: no $p here"; return 1; }; done; }

# A check with its verdict: check "what holds" command...
check() { local what="$1"; shift; if "$@" >/dev/null 2>&1; then ok "$CURRENT: $what"; else bad "$CURRENT: not so: $what (e2e/results/$CURRENT.*)"; fi; }

# The scenario's own configuration, and its path. Auri writes what is switched into it. KEYMAP names
# a key map of e2e/fixtures/ to lie beside it.
config() { # text of config.toml
  [ -z "${KEYMAP:-}" ] || cp "e2e/fixtures/$KEYMAP.toml" "e2e/results/$CURRENT.d/keymap.toml"
  printf '%s' "$1" > "e2e/results/$CURRENT.d/config.toml"; echo "$R/e2e/results/$CURRENT.d/config.toml"
}

session() { e2e/harness/session.sh --wm -- "$@" 2>&1 | grep -v "$FILTER" || true; } # to print nothing is no failure
# The keys of a steps file pressed in an application: steps name file application...
steps() {
  local name="$1" file="$2"; shift 2
  AURI_SPEECH="${AURI_SPEECH-recording}" session e2e/harness/scenario_steps.sh "$name" "e2e/steps/$file.steps" -- "$@" > "e2e/results/$name.out"
}

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)"
# A transcript compared as it is with the golden one, but for Auri's version: golden name [golden's name]
golden() {
  local t="e2e/results/$1.transcript" g="e2e/golden/${2:-$1}.transcript"
  # One that was not written did not run: it fails, and no golden comes from it.
  [ -s "$t" ] || { bad "$1 wrote no transcript (e2e/results/$1.*)"; return; }
  sed -i "s/\(Auri\(, version\)\{0,1\}\) ${VERSION//./\\.}/\1 X.Y.Z/" "$t"
  if [ "$BLESS" = 1 ] && [ -z "${2:-}" ]; then cp "$t" "$g"; ok "$1 (golden written)"; return; fi
  [ -f "$g" ] || { bad "$1 has no golden transcript"; return; }
  if diff -u "$g" "$t" > "e2e/results/$1.diff"; then ok "$1${2:+ (the words of $2)}"; else bad "$1 (e2e/results/$1.diff)"; fi
}
# Only the lines that begin with these words are kept of a transcript: only name 'say|cue'
only() { local t="e2e/results/$1.transcript"; grep -E "^($2) " "$t" > "e2e/results/$1.kept"; mv "e2e/results/$1.kept" "$t"; }
# What was said and the sounds that were played, without what was left unsaid and why; KEEP adds brl, what
# was shown in braille.
said() { only "$1" "say|cue${KEEP:+|$KEEP}"; golden "$@"; }
# What the scenario put on the clipboard (SHOW_CLIPBOARD=1), lines ended by a bar.
clipboard_is() { check "the clipboard has what was copied" grep -q "^clipboard: $1$" "e2e/results/$CURRENT.out"; }
# A value from the statistics Auri wrote as it ended, by an expression of Python over j.
stat() { python3 -c "import json,sys; j=json.load(open('e2e/results/$1.stats.json')); print(eval(sys.argv[1]))" "$2"; }
# Built once in a run, whichever scenario comes first: once name command... (its output in e2e/results/<name>.build)
once() {
  local name="$1"; shift
  ( flock 9
    [ -f "e2e/results/$name.built" ] || { if "$@" > "e2e/results/$name.build" 2>&1; then echo 1; else echo 0; fi > "e2e/results/$name.built"; }
    [ "$(cat "e2e/results/$name.built")" = 1 ] ) 9> "e2e/results/$name.lock"
}
