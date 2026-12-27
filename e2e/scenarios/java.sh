# Java programs, read through Auri's agent in them (java/): Swing and JavaFX. The session leaves Java
# programs alone, so that no other scenario meets one; these switch the agent on.
#
# JavaFX is no part of a JDK: its scenarios run where AURI_E2E_JAVAFX names a directory with the modules of
# OpenJFX for this machine, or the system has them.

java_build() ( set -e; java/build.sh; javac --release 8 -nowarn -d target/java/fixtures e2e/fixtures/java/Swing*.java )
java_ready() { needs java javac || return; once java_programs java_build || { bad "$CURRENT: Auri's agent or a program does not build (e2e/results/java_programs.build)"; return 1; }; }
# A system may name a bridge of its own for every Java program and have it for some of its Javas only. A
# program of a Java without it would not start: these are read through the agent alone.
ALONE_IN_JAVA="-Djavax.accessibility.assistive_technologies="
SWING="java $ALONE_IN_JAVA -cp target/java/fixtures"

java_reads() { # steps command...
  local mode="${JAVA_MODE:-}"
  AURI_SPEECH=recording KEY_DELAY="${KEY_DELAY:-0.6}" APP_START_DELAY="${APP_START_DELAY:-4}" session env AURI_JAVA="$mode" \
    e2e/harness/scenario_steps.sh "$CURRENT" "e2e/steps/$1.steps" -- "${@:2}" > "e2e/results/$CURRENT.out"
}
# shellcheck disable=SC2086 # the command is words
swing() { java_ready && java_reads "$1" $SWING "$2" && said "$CURRENT"; }
# Which step of a progress bar is caught first depends on timing.
steps_of_progress() { sed -i -E 's/Copying:, [0-9]+ percent/Copying:, N percent/' "e2e/results/$CURRENT.transcript"; }

# A form: fields with labels, a password, check boxes, radio buttons, a combo box, a slider, a dialog, menus.
add java_form swing java_form SwingForm
# Tabs, a list, a tree, a table with a column of check boxes, a text of several lines.
add java_views swing java_views SwingViews
# An editor that is a component of the program's own, with completions beside the caret.
add java_editor swing java_editor SwingEditor
# What large Java programs do with components of their own: completions that take the keyboard, a combo box
# drawn from objects, menu items of one class, a warning with a box that silences it.
add java_ide swing java_ide SwingIde
# shellcheck disable=SC2086
java_progress() { java_ready && java_reads java_progress $SWING SwingProgress; steps_of_progress; said java_progress; }
add java_progress KEY_DELAY=0.9 java_progress
# A program started with the agent in it (auri java run), Auri giving it to none by itself; also on a virtual
# machine that takes no agent while it runs. The window may be said by its title before the agent links.
java_started() { # options of java...
  java_ready || return
  java_reads java_started "$AURI" java run java "$@" -cp target/java/fixtures SwingForm
  only "$CURRENT" 'say|cue'; sed -i '2{/^say  "Swing Form"$/d}' "e2e/results/$CURRENT.transcript"; golden "$CURRENT"
}
add java_started JAVA_MODE=started java_started "$ALONE_IN_JAVA"
add java_started_closed JAVA_MODE=started java_started "$ALONE_IN_JAVA" -XX:+DisableAttachMechanism

openjfx() {
  local d
  for d in "${AURI_E2E_JAVAFX:-}" /usr/lib/jvm/*/lib /usr/share/openjfx/lib /usr/lib/jvm/openjfx; do
    [ -n "$d" ] && compgen -G "$d/javafx*controls*.jar" >/dev/null && { echo "$d"; return; }
  done; return 1
}
fx_build() { javac --release 17 -nowarn --module-path "$1" --add-modules javafx.controls -d target/java/fxfixtures e2e/fixtures/java/Fx*.java; }
fx() { # steps class
  java_ready || return
  local modules; modules="$(openjfx)" || { skip "$CURRENT: no OpenJFX (AURI_E2E_JAVAFX names its directory)"; return; }
  once fx_programs fx_build "$modules" || { bad "$CURRENT: the JavaFX programs do not build (e2e/results/fx_programs.build)"; return; }
  # Drawn without the graphics card, which a session without a screen has none of.
  java_reads "$1" java "$ALONE_IN_JAVA" --module-path "$modules" --add-modules javafx.controls -Dprism.order=sw \
    -Djavafx.cachedir="$R/e2e/results/$CURRENT.d/cache" -cp target/java/fxfixtures "$2"
  steps_of_progress; said "$CURRENT"
}
add fx_form APP_START_DELAY=6 fx fx_form FxForm
add fx_views APP_START_DELAY=6 fx fx_views FxViews
add fx_progress APP_START_DELAY=6 KEY_DELAY=0.9 fx java_progress FxProgress
