#!/usr/bin/env bash
# Time one build of Auri against another on the same keys, interleaved
# (base, new, base, new, ...), in isolated sessions, silent. Prints the
# median over the runs of: event or key to speech request (p50, p95, max)
# and accessibility calls, for each scenario and build.
#
#   e2e/timing.sh BASE_BIN NEW_BIN [RUNS]
#
# Run nothing else meanwhile (cargo, docker, other sessions): it skews both.
set -u
[ $# -ge 2 ] || { echo "usage: e2e/timing.sh BASE_BIN NEW_BIN [RUNS]" >&2; exit 2; }
BASE="$(realpath "$1")"; NEW="$(realpath "$2")"; RUNS="${3:-3}"
for b in "$BASE" "$NEW"; do [ -x "$b" ] || { echo "not an executable: $b" >&2; exit 2; }; done
E="$(cd "$(dirname "$0")" && pwd)"; R="$E/.."; cd "$R"
FILTER='dbus-daemon\|MESA\|DRI3\|^\s*$\|portal\|xfce\|xfconf\|Terminated\|Killed\|dbus-run-session'
# Only this comparison's statistics are counted.
rm -rf e2e/results/timing; mkdir -p e2e/results/timing
printf '[presentation]\nread_pages_on_load = false\n' > e2e/results/timing/quiet.toml
keep() { # name: the statistics of one run, or a note that it wrote none
  if [ -s "e2e/results/$1.stats.json" ]; then mv "e2e/results/$1.stats.json" e2e/results/timing/; else echo "no statistics from $1 (see e2e/results/$1.log)" >&2; fi
}
run() { # build-label binary scenario steps page click delay run
  rm -f "e2e/results/timing_$1_$3_$8".*
  AURI_BIN="$2" AURI_CONFIG="$R/e2e/results/timing/quiet.toml" AURI_SPEECH=recording AURI_FIRST=1 APP_START_DELAY=8 KEY_DELAY="$7" PRE_KEYS="$6" \
    e2e/harness/session.sh --wm -- e2e/harness/scenario_steps.sh "timing_$1_$3_$8" "$4" -- \
    e2e/harness/browser.sh chromium --hide-procs "file://$R/e2e/fixtures/pages/$5" 2>&1 | grep -v "$FILTER" >/dev/null
  keep "timing_$1_$3_$8"
}
widgets() { # build-label binary toolkit run
  rm -f "e2e/results/timing_$1_$3_$4".*
  AURI_BIN="$2" AURI_SPEECH=recording e2e/harness/session.sh --wm -- e2e/harness/scenario_steps.sh "timing_$1_$3_$4" "e2e/steps/$3_widgets.steps" -- \
    python3 "e2e/fixtures/$3_widgets.py" 2>&1 | grep -v "$FILTER" >/dev/null
  keep "timing_$1_$3_$4"
}
for i in $(seq 1 "$RUNS"); do
  for b in base new; do
    bin="$BASE"; [ "$b" = new ] && bin="$NEW"
    run "$b" "$bin" article e2e/steps/web_timing.steps article.html "xdotool mousemove 500 600 click 1" 0.5 "$i"
    run "$b" "$bin" large e2e/steps/web_large.steps large.html "xdotool mousemove 500 600 click 1" 0.5 "$i"
    run "$b" "$bin" table e2e/steps/web_table.steps controls.html "xdotool mousemove 500 700 click 1" 0.8 "$i"
    widgets "$b" "$bin" gtk3 "$i"
    widgets "$b" "$bin" qt6 "$i"
  done
done
python3 - <<'PY'
import json, glob, statistics
print(f"{'scenario':10} {'build':5} {'p50 ms':>8} {'p95 ms':>8} {'max ms':>8} {'calls':>8} {'runs':>5}")
for scenario in ["article", "large", "table", "gtk3", "qt6"]:
    for build in ["base", "new"]:
        stats = [json.load(open(f)) for f in sorted(glob.glob(f"e2e/results/timing/timing_{build}_{scenario}_*.stats.json"))]
        # A run that said nothing has no latencies: it counts for its calls only.
        lat = [s["event_to_speech_request_ms"] for s in stats if s.get("event_to_speech_request_ms") and s["event_to_speech_request_ms"].get("p50") is not None]
        if not stats:
            print(f"{scenario:10} {build:5} (no runs)"); continue
        m = lambda k: statistics.median(l[k] for l in lat) if lat else float("nan")
        calls = statistics.median(s["accessibility_calls"] for s in stats)
        print(f"{scenario:10} {build:5} {m('p50'):8.2f} {m('p95'):8.2f} {m('max'):8.1f} {calls:8.0f} {len(stats):5}")
PY
