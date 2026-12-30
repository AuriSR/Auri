# Testing

This page says which kinds of test Auri has, which one to write, and how to
run them without your desktop noticing.

## Which test to write

| What changed | Test |
|---|---|
| what is said, in which order, on which event or command | `crates/auri-core/tests/behavior/`, against the tree in memory |
| wording, labels, braille abbreviations | the tables in `crates/auri-rules/tests/behavior/`, or `auri-i18n` |
| parsing, matching, arithmetic | a unit test beside the code |
| how something is read from the bus | `auri-atspi`, with its stand-in bus |
| what a terminal shows | a recording in `crates/auri-terminal/tests/casts/` |
| Auri's windows | `auri-ui`, on a display of the tests' own |
| that a real application gives what the other tests assume | a scenario in `e2e/scenarios/` |

Take the cheapest one that would have caught the fault. A scenario takes half
a minute and tells you that something is wrong; a test of the core takes a
millisecond and tells you what. A fault found in a real application usually
ends as a test of the core that builds the same tree, and a scenario only if
nobody knew that applications do this.

## Running the tests

```sh
cargo test -p auri-core          # one crate
cargo test -p auri-core review   # only what has "review" in its name
scripts/check.sh                 # everything a pull request is measured by
```

Each crate has one program for its tests in `tests/behavior/`, with a folder
for each subject. Add a file to the folder it belongs to and name it in the
folder's `mod.rs`. Do not add a file directly under `tests/`: Cargo links
every such file as a program of its own with all of Auri in it, which once
made up most of the time and several hundred gigabytes of a build.

Tests of the core run on tokio's paused clock (`start_paused = true`), so a
pause of a second takes no time. Write new ones that way. Where a test must
wait for a real process, it waits for what it is waiting for, with a limit,
and not for a fixed time.

No test may open a window, make a sound or press a key on the desktop of the
person who runs it. The tests of `auri-ui` start their own X server
(`crates/auri-ui/src/testing.rs`), and are skipped where there is no `Xvfb`.
The tests of the X11 backend press keys, and run only inside a session of the
scenarios; elsewhere they return at once.

## A test of the core

`auri-testkit` has the accessibility tree in memory, `MockProvider`. A test
builds a tree, starts a `Core` with a recording speech backend, pushes the
events an application would send and compares what was said:

```rust
#[tokio::test(start_paused = true)]
async fn a_toggle_button_pressed_while_focused_says_pressed() {
    let h = Harness::start(tree(), Duration::from_millis(10));
    h.focus(BOLD).await;
    h.change(BOLD, |s| s.states = s.states.with(State::Pressed));
    h.settle().await;
    assert_eq!(h.said_after(1), vec!["pressed"]);
}
```

`tests/behavior/support/` has harnesses for pages, terminals, spreadsheets and
profiles. The name of a test is the rule it checks, as a sentence. When it
fails, the name should be enough to know what is broken.

The provider can also be made slow, silent or wrong, which is how the tests
about hanging applications work.

## Tests that keep a file

Some expected results are too long to write in a test. They are files in the
repository, and a variable writes them anew:

| Files | Written by |
|---|---|
| `crates/auri-rules/tests/behavior/*.txt`: every role and state, said and in braille | `AURI_WRITE_TABLES=1 cargo test -p auri-rules roles` |
| the settings and keys in the user guide | `AURI_WRITE_GUIDE=1 cargo test -p auri guide_reference` |
| `crates/auri-terminal/tests/{narration,outside,wayland}/`: what is said of a recording, seen from inside, from outside in an X11 session and in a Wayland session | `BLESS=1 cargo test -p auri-terminal --test behavior narration` |
| `e2e/golden/`: what is said in a scenario | `e2e/run.sh --bless NAME` |

Read the difference before you commit it. It is the change your users will
hear.

## End-to-end scenarios

A scenario starts a real application and Auri in a session of their own,
presses keys, and compares what Auri said with `e2e/golden/`. The session has
its own X server, buses, home directory and speech server. Its sound goes into
a file.

```sh
cargo build --release
e2e/run.sh --list                # the groups and what is in them
e2e/run.sh chromium_table        # one
e2e/run.sh terminal 'keys_*'     # a group, and those that match
e2e/run.sh                       # everything that needs nothing special
e2e/run.sh --all                 # also Firefox, Wine, Java and Wayland
```

Run the ones your change is about. Everything takes about three quarters of an
hour, and is for changes that reach everywhere and before a release.

They are kept from slowing the computer down: at most four run at once, in a
systemd scope with half of the processor and the lowest claim to it. One that
fails is run again alone, because a busy computer can make an application
late. One that keeps passing only the second time has a fault in its timing;
repair it.

After a failure, `e2e/results/` has the transcript, the difference, Auri's log
and what the application wrote, all under the scenario's name.

### Adding one

A steps file in `e2e/steps/` has one step for each line: what it is for, a
bar, and the keys.

```text
the next heading|h
into the search field, and a word|Tab type:linux
```

`e2e/harness/scenario_steps.sh` lists everything a step can do besides
pressing keys. A line in the group's file under `e2e/scenarios/` gives the
scenario its name, its application and its variables; `e2e/lib.sh` has the
helpers and says what a scenario may write. Then write the golden transcript
with `--bless`, and read it as if you heard it.

Mind that a step waits a fixed time for the application. If the transcript
differs between two runs, raise `KEY_DELAY` for that scenario or wait for
something in the step; do not bless whichever came last.

### What they need

`Xvfb`, `i3`, `xdotool`, `at-spi2-core`, Speech Dispatcher, eSpeak NG, Python
with GObject, and the application of each scenario. What is missing is said as
`SKIP`, and does not fail the run. Firefox runs in a container that
`e2e/harness/firefox-container/Dockerfile` describes. The Wayland scenarios
need `mutter`, which they run without a screen.

## What is tested only by hand

Real keyboards through the key helper: the scenarios use a stand-in for the
devices. Braille displays: the stand-in speaks BRLTTY's protocol, but no
display was built into a test. How it sounds: nothing checks that a voice is
pleasant or a pause is where it should be. And whether it is good to use,
which only people who depend on it can say.

## Finding what no test checks

`cargo mutants -p CRATE` changes the code in many small ways and reports the
changes no test noticed. It works best on the crates that only compute, such
as `auri-text` and `auri-rules`. It copies the repository unless you add
`--in-place`, and then nothing else may build meanwhile.
