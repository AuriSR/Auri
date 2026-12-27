#!/usr/bin/env bash
# One end-to-end scenario driven by a steps file: start an application, start
# Auri, press the keys of each step, stop Auri. Runs inside session.sh --wm.
# usage: scenario_steps.sh <name> <steps file> -- <application command...>
# A steps file has one step per line: "what the step does|key key key".
# Keys are xdotool key names, those joined by commas pressed in one quick run;
# "mouse:X:Y" moves the pointer to X, Y of the active window, as a mouse
# would (through XTEST); "gamma:WORD" writes WORD and whether the screen is
# black (the Screen Curtain) to <name>_gamma.transcript; "frames:WORD" writes WORD
# and the frames of the visual highlight on the screen to <name>_frames.transcript;
# "shot:WORD" takes a picture of the screen, <name>_WORD.png; "activate:TITLE" brings
# the window of that title (underscores for spaces) to the front, as a click on it
# would; "notify:SUMMARY:BODY" sends a desktop notification (underscores for spaces);
# "type:TEXT" types a text (underscores for spaces); "wait:SECONDS" waits; "heard:N:TEXT"
# waits until TEXT (underscores for spaces) was said the Nth time, twenty seconds at most;
# lines starting with # are comments.
set -u
# Types keys and starts programs: only ever inside the isolated session.
[ -n "${AURI_E2E_ROOT:-}" ] || { echo "$0: not inside the isolated session (use e2e/harness/session.sh)" >&2; exit 97; }
{ [ "${DISPLAY:-}" != ":0" ] || [ "${AURI_E2E_ALLOW_DISPLAY0:-0}" = 1 ]; } || { echo "$0: refusing to use display :0" >&2; exit 97; }
# Wait for a process to end, but not forever: one that does not end is killed and reported.
await_exit() { local n=0; while kill -0 "$1" 2>/dev/null && [ "$n" -lt 150 ]; do sleep 0.1; n=$((n+1)); done
  if kill -0 "$1" 2>/dev/null; then echo "$0: process $1 did not exit within 15 seconds; killing it" >&2; kill -9 "$1"; fi; wait "$1"; }
NAME="$1"; STEPS="$2"; shift 3
E="$(cd "$(dirname "$0")/.." && pwd)"; AURI="${AURI_BIN:-$E/../target/release/auri}"
OUT="$E/results"; mkdir -p "$OUT"; rm -f "$OUT/${NAME}_gamma.transcript" "$OUT/${NAME}_frames.transcript"
# AURI_SPEECH=recording uses the silent recording backend instead of the private speech server;
# AURI_SPEECH=espeak gives Auri no speech server, and its own eSpeak NG speaks into a file.
# Auri's sounds are recorded in the transcript and never played, either way.
if [ "${AURI_SPEECH:-speechd}" = recording ]; then SPEECH_ARGS=(--speech recording)
elif [ "${AURI_SPEECH:-speechd}" = espeak ]; then SPEECH_ARGS=(--speech-socket "$XDG_RUNTIME_DIR/no-speech-server" --no-autospawn --sound recording)
else SOCK="$("$E/harness/speechd/start.sh")" && [ -n "$SOCK" ] || { echo "$0: no private speech server" >&2; exit 97; }; SPEECH_ARGS=(--speech-socket "$SOCK" --speech-module espeak-ng --no-autospawn --sound recording); fi
start_app() { "$@" >"$XDG_RUNTIME_DIR/app.log" 2>&1 & APP=$!; sleep "${APP_START_DELAY:-3}"; }
# BRAILLE=1 gives Auri a braille display of 40 cells (a stand-in for BRLTTY's
# server) that records what is written to it in <name>.display. A key
# "brl:fwinrt" presses a key of the display: fwinlt, fwinrt, lnup, lndn, route:N,
# dots:N (typed on its braille keyboard), backspace, enter.
BRL=""
if [ "${BRAILLE:-0}" = 1 ]; then
  BRL_HOST="$XDG_RUNTIME_DIR/brlapi.host"; BRL_KEYS="$XDG_RUNTIME_DIR/brlapi.keys"
  python3 "$E/harness/brlapi_display.py" "$BRL_HOST" "$OUT/$NAME.display" "$BRL_KEYS" & BRL=$!
  n=0; while [ ! -f "$BRL_HOST" ] && [ "$n" -lt 50 ]; do sleep 0.1; n=$((n+1)); done
  [ -f "$BRL_HOST" ] || { echo "$0: the stand-in display did not start" >&2; exit 97; }
  export BRLAPI_HOST="$(cat "$BRL_HOST")" BRLAPI_AUTH=none; unset AURI_BRAILLE
fi
# AURI_FIRST=1 starts Auri before the application (required for Chromium-family applications).
[ "${AURI_FIRST:-0}" = 1 ] || start_app "$@"
"$AURI" run "${SPEECH_ARGS[@]}" --transcript "$OUT/$NAME.transcript" --stats-file "$OUT/$NAME.stats.json" \
        --log-level "${AURI_LOG:-warn}" ${AURI_CONFIG:+--config "$AURI_CONFIG"} ${AURI_ARGS:-} 2>"$OUT/$NAME.log" & AURI_PID=$!
sleep "${AURI_START_DELAY:-2}"
[ "${AURI_FIRST:-0}" = 1 ] && start_app "$@"
[ -n "${PRE_KEYS:-}" ] && { eval "$PRE_KEYS"; sleep 0.6; }
while IFS='|' read -r label keys; do
  case "$label" in ''|'#'*) continue;; esac
  # Keys joined by commas go in one quick run: a command pressed twice.
  for k in $keys; do
    case "$k" in
      # A stand-in that is gone (an unknown key ends it) fails the step, never hangs the run.
      brl:*) k="${k#brl:}"
        timeout 5 sh -c 'printf "%s\n" "$1" > "$2"' _ "${k//:/ }" "$BRL_KEYS" || { echo "$0: the stand-in braille display took no key $k" >&2; exit 1; };;
      mouse:*) k="${k#mouse:}"; xdotool getactivewindow mousemove --window %1 "${k%%:*}" "${k#*:}";;
      gamma:*) python3 "$E/harness/gamma.py" "${k#gamma:}" >> "$OUT/${NAME}_gamma.transcript";;
      frames:*) "$E/harness/frames.sh" "${k#frames:}" >> "$OUT/${NAME}_frames.transcript";;
      shot:*) ! command -v import >/dev/null || import -window root "$OUT/${NAME}_${k#shot:}.png";;
      notify:*) k="${k#notify:}"; k="${k//_/ }"; notify-send "${k%%:*}" "${k#*:}";;
      type:*) k="${k#type:}"; xdotool type --delay 20 "${k//_/ }";;
      wait:*) sleep "${k#wait:}";;
      heard:*) k="${k#heard:}"; t="${k#*:}"; n=0
        until [ "$(cat "$OUT/$NAME"*.transcript 2>/dev/null | grep '^say' | grep -cF -- "${t//_/ }")" -ge "${k%%:*}" ]; do
          sleep 0.1; n=$((n+1)); [ "$n" -lt 200 ] || { echo "$0: not heard within 20 seconds: $k" >&2; break; }
        done;;
      # "move:TITLE:X:Y" moves a window as a user would; "place:TITLE" writes where it is, <name>_place.transcript.
      move:*) k="${k#move:}"; at="${k#*:}"; t="${k%%:*}"
        xdotool search --limit 1 --name "^${t//_/ }\$" windowmove --sync "${at%%:*}" "${at#*:}";;
      place:*) k="${k#place:}"
        xwininfo -id "$(xdotool search --limit 1 --name "^${k//_/ }\$")" | grep -E 'Absolute|Width|Height' | tr -s ' \n' ' ' >> "$OUT/${NAME}_place.transcript"
        echo >> "$OUT/${NAME}_place.transcript";;
      activate:*) k="${k#activate:}"
        timeout 5 xdotool search --sync --limit 1 --name "^${k//_/ }\$" windowactivate --sync || { echo "$0: no window $k to bring to the front" >&2; exit 1; };;
      *) xdotool key ${k//,/ };;
    esac
    sleep "${KEY_DELAY:-0.6}"
  done
done < "$STEPS"
sleep "${SETTLE:-0}"
# SHOW_CLIPBOARD=1 prints what Auri put on the clipboard (it holds it only while it runs).
[ "${SHOW_CLIPBOARD:-0}" = 1 ] && echo "clipboard: $(python3 "$E/harness/clipboard_get.py" | tr '\n' '|')"
kill -TERM $AURI_PID; await_exit $AURI_PID; RC=$?
# SHOW_PRONOUNCE=1 prints the user's files of pronunciation Auri wrote (dictionaries, symbols).
[ "${SHOW_PRONOUNCE:-0}" = 1 ] && (cd "$XDG_CONFIG_HOME/auri" 2>/dev/null && for f in $(find dictionaries symbols-*.dic -type f 2>/dev/null | sort); do echo "== $f"; cat "$f"; done)
# SHOW_PROFILES=1 prints the configuration profiles Auri wrote, their triggers and the normal configuration.
[ "${SHOW_PROFILES:-0}" = 1 ] && (cd "$XDG_CONFIG_HOME/auri" 2>/dev/null && find config.toml profile-triggers.toml profiles -type f 2>/dev/null | sort | while IFS= read -r f; do echo "== $f"; cat "$f"; done)
# SHOW_ADDONS=1 prints the add-ons that are installed, and which of them are disabled.
[ "${SHOW_ADDONS:-0}" = 1 ] && { "$AURI" addon list; echo "== addons-state.toml"; cat "$XDG_CONFIG_HOME/auri/addons-state.toml" 2>/dev/null; }
# SHOW_VIEWER_PLACE=1 prints the speech viewer's place and size the interface kept.
[ "${SHOW_VIEWER_PLACE:-0}" = 1 ] && echo "viewer place: $(cat "$XDG_STATE_HOME/auri/speech-viewer.json" 2>/dev/null)"
kill $APP 2>/dev/null; pkill -f "$HOME/browser-profile" 2>/dev/null
[ -n "$BRL" ] && kill "$BRL" 2>/dev/null
pkill -f "$HOME/ffprofile" 2>/dev/null
[ -f "$XDG_RUNTIME_DIR/spd.bgpid" ] && kill "$(cat "$XDG_RUNTIME_DIR/spd.bgpid")" 2>/dev/null
echo "auri exit code: $RC"
exit $RC
