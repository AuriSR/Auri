# Auri's keys on X11, and what is said of what is typed.

# The tests of the X11 backend, which press keys and so run in a session only.
x11_backend() {
  cargo test -q -p auri-input --test x11 --no-run > e2e/results/x11_backend.build 2>&1 || { bad "x11_backend does not build (e2e/results/x11_backend.build)"; return; }
  # Without a window manager, which would take the focus from the tests' window as the layout changes.
  e2e/harness/session.sh -- cargo test -q -p auri-input --test x11 -- --test-threads=1 > e2e/results/x11_backend.out 2>&1
  check "every test of the X11 backend passes" grep -Eq 'test result: ok\. [4-9][0-9] passed; 0 failed' e2e/results/x11_backend.out
}
add x11_backend x11_backend

# Applications report the changes of focus that a grab causes in an order that depends on
# timing, so what was said is compared, not what was left unsaid between.
commands() { # toolkit
  local n="keys_commands_$1"
  AURI_E2E_NAME="$n" FIXTURE="$1" session e2e/harness/scenario_keys.sh commands > "e2e/results/$n.out"
  check "the changes of window that holding the Auri key causes are recognized" grep -q "caused by Auri's own key" "e2e/results/$n.transcript"
  said "$n"
  check "the quit command ends Auri" grep -q "exit code after quit command: 0" "e2e/results/$n.out"
  check "the title of the window asked for three times is on the clipboard" grep -q "^clipboard: Auri [A-Za-z0-9]* Fixture$" "e2e/results/$n.out"
}
for t in gtk3 gtk4 qt6; do add "keys_commands_$t" commands "$t"; done

keys_capslock() {
  session e2e/harness/scenario_keys.sh capslock > e2e/results/keys_capslock.out
  local seen; seen="$(grep '^caps\|^saved' e2e/results/keys_capslock.out | awk '{print $NF}' | tr '\n' ' ')"
  check "Caps Lock as an Auri key: one press does not lock, two do, a change of layout is survived, and it is given back after kill -9 (saw: $seen)" \
    [ "$seen" = "off off on off off 1 0 on off " ]
}
add keys_capslock keys_capslock

# The scenario types z and q into the password field and nowhere else: neither may be part of anything said.
nothing_leaked() { [ -s "$1" ] && ! grep -Eq '^say .*([" ,]|^)(z|q|zq)([" ,.]|$)' "$1"; }
text() { # toolkit echo
  local n="text_$1_$2"
  FIXTURE="$1" session e2e/harness/scenario_text.sh "$2" > "e2e/results/$n.out"
  check "what is typed into a password field is not said" nothing_leaked "e2e/results/$n.transcript"
  said "$n"
}
for t in gtk3 gtk4 qt6; do add "text_${t}_characters" text "$t" characters; done
add text_gtk3_words text gtk3 words

# Word echo from the configuration file is that of --echo words, and a value that is wrong is
# told once and costs only its own setting.
config_gtk3() {
  AURI_E2E_NAME=config_gtk3 AURI_ECHO_ARGS="--config $(config $'[keyboard]\necho = "words"\nlayout = "sideways"\n')" FIXTURE=gtk3 \
    session e2e/harness/scenario_text.sh words > e2e/results/config_gtk3.out
  check "a problem in the configuration file is said at the start" grep -q '^say  "The configuration file has 1 problem' e2e/results/config_gtk3.transcript
  sed -i '/The configuration file has/d' e2e/results/config_gtk3.transcript; said config_gtk3 text_gtk3_words
}
add config_gtk3 config_gtk3

# Qt puts the password itself into its notifications of changes: it is not in the log at any level.
text_qt6_trace() {
  AURI_E2E_NAME=text_qt6_trace AURI_LOG=trace FIXTURE=qt6 session e2e/harness/scenario_text.sh both > e2e/results/text_qt6_trace.out
  local log=e2e/results/text_qt6_trace.log
  check "the trace log was written" [ "$(wc -l < $log)" -ge 5 ]
  # The word is not written here in one piece: the runner looks for it in every result.
  check "no password in the trace log" bash -c "! grep -q 'hunter''2' $log && ! grep -Eq '(text|data|content|payload)[=:] ?\"?(z|q|zq)\"?( |\$)' $log"
  check "what is typed into a password field is not said" nothing_leaked e2e/results/text_qt6_trace.transcript
}
add text_qt6_trace text_qt6_trace

# With typing echo off, keys pressed almost at once say nothing, and a command typed right up to Enter
# is not read with what it writes. The terminals are in terminal.sh.
typed_fast_gtk3() {
  AURI_CONFIG="$(config $'[keyboard]\necho = "none"\n')" PRE_KEYS="$R/e2e/harness/type_fast.sh" steps typed_fast_gtk3 typed_fast python3 e2e/fixtures/gtk3_form.py
  said typed_fast_gtk3
}
add typed_fast_gtk3 APP_START_DELAY=5 SETTLE=1 typed_fast_gtk3

# What is reported is this computer's: only that it is, and when. The first of two presses
# is said where the second does not come before it.
resource_monitor() {
  AURI_CONFIG="$(config $'[keyboard]\necho = "characters"\n')" SHOW_CLIPBOARD=1 steps resource_monitor resource_monitor python3 e2e/fixtures/gtk3_form.py
  sed -i -E 's/"([0-9]+ (day|hour|minute|second)s?(, )?)+"/"UPTIME"/; /^say +"RAM: /d' e2e/results/resource_monitor.transcript
  said resource_monitor
  check "the report whose key was pressed twice is on the clipboard" grep -q '^clipboard: RAM: [0-9.]* .* of .* used' e2e/results/resource_monitor.out
}
add resource_monitor APP_START_DELAY=5 resource_monitor
