# Speech through the speech server and Auri's own eSpeak NG, and how fast it follows the focus.

# Four presses of Tab 30 ms apart: whatever is passed over, what is said is in the order
# of the focus and ends on the last object.
rapid() {
  session e2e/harness/scenario_tab.sh rapid 4 0 -- python3 e2e/fixtures/qt6_form.py > e2e/results/rapid.out
  check "what is said is in the order of the focus and ends on the last object" python3 e2e/harness/in_order.py e2e/results/rapid.transcript \
    "Name:, edit" "Password, password edit" "Play sound, check box, checked" "Show banner, check box, not checked" "Notes, edit, multi-line"
}
add_alone rapid KEY_DELAY=0.03 SETTLE=1.5 rapid

# The keys and the words of gtk4_widgets; the sound goes into a file of the session.
espeak() { # name
  needs espeak-ng || return
  # shellcheck disable=SC2016 # expanded inside the session
  session bash -c 'e2e/harness/scenario_steps.sh "$1" e2e/steps/gtk4_widgets.steps -- python3 e2e/fixtures/gtk4_widgets.py
    stat -c "sound: %s" "$AURI_E2E_ROOT/espeak-sound.raw"' _ "$1" > "e2e/results/$1.out"
  said "$1" gtk4_widgets
  check "eSpeak NG made the sound" [ "$(sed -n 's/^sound: //p' "e2e/results/$1.out")" -gt 100000 ]
}
# Where no speech server can be reached.
espeak_fallback() { espeak espeak_fallback; check "why eSpeak NG speaks is in the log" grep -q "eSpeak NG speaks" e2e/results/espeak_fallback.log; }
add espeak_fallback AURI_SPEECH=espeak espeak_fallback
# Changed to by a profile of the application.
espeak_profile() {
  local c; c="$(config "$QUIET_TOML")"; mkdir -p "${c%/*}/profiles"
  printf '[speech]\nsynthesizer = "espeak"\n' > "${c%/*}/profiles/Espeak.toml"; printf '[triggers]\n"app:python3" = "Espeak"\n' > "${c%/*}/profile-triggers.toml"
  AURI_CONFIG="$c" espeak espeak_profile
  check "the profile changed the synthesizer" grep -q "speech changed synthesizer synthesizer=Espeak" e2e/results/espeak_profile.log
}
add espeak_profile AURI_LOG=info espeak_profile

# NVDA's Select Synthesizer dialog: from the application, and over the settings window, whose panel
# follows; then where no speech server can be reached: the one that cannot be loaded is told.
synthesizer() { steps "$1" "$2" python3 e2e/fixtures/gtk3_form.py; said "$1"; }
add ui_synthesizer APP_START_DELAY=3 KEY_DELAY=0.8 synthesizer ui_synthesizer ui_synthesizer
add ui_synthesizer_not_loaded AURI_SPEECH=espeak APP_START_DELAY=3 KEY_DELAY=0.8 synthesizer ui_synthesizer_not_loaded ui_synthesizer
# Eloquence speaks where its languages are built (eloquence/build.sh).
eloquence() {
  [ -f target/eloquence/klatt.tables ] || { skip "ui_eloquence: eloquence/build.sh was not run"; return; }
  synthesizer ui_eloquence ui_eloquence
  check "Eloquence spoke" grep -q "Eloquence speaks through this output" e2e/results/ui_eloquence.log
  check "no message of it failed" [ "$(grep -c "Eloquence did not speak" e2e/results/ui_eloquence.log)" = 0 ]
}
add ui_eloquence AURI_E2E_ELOQUENCE="$PWD/target/eloquence" AURI_LOG=info AURI_SPEECH=espeak APP_START_DELAY=3 KEY_DELAY=0.8 eloquence
