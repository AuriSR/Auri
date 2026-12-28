# AGENTS.md

This file provides guidance to coding agents when working with code in this repository. `CLAUDE.md` imports it.

Auri is a screen reader for Linux, written in Rust. It speaks the screen and shows it in braille for people who cannot see it. It follows NVDA, the screen reader for Windows, in keys, wording and behavior.

`docs/developer/` explains every part of Auri and is kept in step with the code. Read the page about the part you change before you change it; `docs/developer/SUMMARY.md` lists them.

## The desktop you run on may depend on Auri

The person at this computer may be hearing it through Auri right now. Silence or a held keyboard leaves them without a computer.

- Never start `auri` directly. A new Auri takes the place of the running one and grabs the keyboard, also with `--speech recording`. Use a scenario, or `e2e/harness/session.sh --wm -- COMMAND`, which has its own X server, buses and home directory.
- No test or script may open a window, make a sound or press a key on the real desktop.
- Do not load the computer. `scripts/check.sh` and `e2e/run.sh` limit themselves; give your own builds half of the processors (`CARGO_BUILD_JOBS`), and never start several runs of the scenarios at once.
- Stop only processes you started, by their id. A `pkill` by name can hit the user's own programs.

## Commands

```sh
cargo build --release                                      # all programs; the scenarios use this build
wine/build.sh; java/build.sh                               # optional: Windows and Java programs
eloquence/build.sh                                         # optional: the languages of Eloquence

cargo test -p auri-core                                    # one crate
cargo test -p auri-core --test behavior focus::changes     # one file of its behavior tests
cargo test -p auri-core a_name_change_says_the_new_name    # one test
cargo clippy -p auri-core --all-targets -- -D warnings

scripts/check.sh quick                                     # versions, docs, shell scripts, format; builds nothing
scripts/check.sh                                           # also Clippy and all tests: what CI runs

e2e/run.sh --list                                          # end-to-end scenarios, by group
e2e/run.sh chromium_table 'keys_*'                         # by name, pattern or group
```

Run the scenarios your change is about. All of them take about three quarters of an hour and are for changes that reach everywhere. After a failure, look in `e2e/results/`.

Never run `cargo fmt`: the tree is not formatted throughout. Format only files you add, with `rustfmt --edition 2021 --config-path rustfmt.toml FILE`. It also formats the modules that file declares, so do not name a `mod.rs` or `lib.rs`.

Some files are written by tests or by the scenarios. Do not edit them by hand. Write them anew and read the difference, because it is what users will hear:

- Settings and keys in the user guide: `AURI_WRITE_GUIDE=1 cargo test -p auri guide_reference`
- The texts to translate, `po/auri.pot`, and every language brought in step with them: `AURI_WRITE_CATALOGS=1 cargo test -p auri catalogs`
- Every role and state, in speech and braille: `AURI_WRITE_TABLES=1 cargo test -p auri-rules roles`
- What is said of terminal recordings: `BLESS=1 cargo test -p auri-terminal --test behavior narration`
- `e2e/golden/`: `e2e/run.sh --bless NAME`

## Architecture

`auri` holds all screen reader state. Whatever could hang it, crash it or needs other rights is a separate program: `auri-ui` (GTK 4 windows, talks to `auri` over the control socket), `auri-inputd` (takes the keyboards in Wayland sessions), one process for each message of a synthesizer library, the Wine host in `wine/`, the Java agent in `java/`, and add-ons. `unsafe` is forbidden in the workspace, so C code lives only in those helpers.

Inside `auri`, one task owns the state without locks: `Core` in `auri-core`, with its loop in `core_run.rs`. A focus change goes this way:

1. `auri-atspi`, the only crate that knows AT-SPI, turns a D-Bus signal into an `AxEvent` and puts it in the bounded `EventQueue`.
2. `Core::on_event` in `dispatch.rs` hands it to the function for its kind, such as `on_focus`, which reads the object as a `Snapshot` through the trait `auri_ax::Provider`.
3. `auri_rules::present`, a pure function, turns the snapshot into typed fragments. Speech and braille are both written from these.
4. The words come from `auri-i18n` and `Lexicon` in `auri-rules`, and go to the queue in `auri-speech`.

Keys are decided on a thread of their own (`auri-input`) and arrive as command names; `run_command` in `dispatch.rs` runs them, wherever they come from. Behind `Provider` are the accessibility bus, the Wine link and the Java link (`crates/auri/src/java_provider.rs`), or in tests the tree in memory of `auri-testkit`. `crates/auri/src/run.rs` puts all parts together.

`docs/developer/architecture.md` has the whole picture, `repository-structure.md` says what each crate is for, and `design-decisions.md` why things are as they are. Read the last one before you undo something.

## Rules of the code

- An event handler reads first and changes state afterwards. Nothing after its "commit point" may wait, so that newer focus can drop it before that without a trace. A task beside the state owner sends its result through a channel.
- Every question to another program has a deadline, and every queue that something outside can fill has a limit.
- When something cannot be read, say nothing: use `unread`, not a message. When Auri stays silent on purpose, call `skip` with the reason; it is in the output log.
- Everything Auri says comes from `auri-i18n`, as a whole sentence. English stands in the code, the other languages in `po/`; a new text brings its Turkish with it. Never join translated pieces or attach a suffix to a value. Use the words of NVDA's Turkish translation where it has them. `docs/developer/translating.md` has the rest.
- For new behavior, read NVDA's source, and Orca's where the thing exists only on Linux. Same keys, wording and order, unless a user would accept the reason for a difference.
- A toolkit's fault that one snapshot shows is repaired in `crates/auri-ax/src/quirks.rs`. One that needs questions or memory gets a module named after it in `auri-atspi`, not an `if` in the general path.
- Text from applications is data. It is never a format, a path or a command, and never goes into the log.
- Files stay under about 500 lines.

Adding a command or a setting touches several tables, and not every omission fails a test. Follow the lists in `docs/developer/keyboard-input.md` ("Adding a command and its key") and `docs/developer/configuration-and-localization.md` ("Adding a setting").

## Tests

Most behavior is tested in `crates/auri-core/tests/behavior/`: build a tree in memory, push the events an application would send, compare what was said. These tests take milliseconds on a paused clock. Add a scenario only for what depends on how a real application behaves. `docs/developer/testing.md` helps to choose.

- Put new tests into a folder of `tests/behavior/` and name the file in its `mod.rs`. A file directly under `tests/` is linked as another program with all of Auri in it.
- Name a test after the rule it checks, as a sentence.
- Wait for the thing itself, with a limit, never for a fixed time.
- If a transcript differs between two runs, repair the timing. Do not bless whichever came last.

## What belongs to a change

- A test that fails without it.
- If users notice it: a line under "Unreleased" in `CHANGELOG.md`, and the user guide in both `docs/user-guide/en` and `docs/user-guide/tr`. The two must have the same headings with the same anchors, or `auri-ui` does not build.
- The page in `docs/developer/` that describes what you changed.

Documents are read with a screen reader: plain sentences, no pictures without words, and a table only where a list will not do.

## Git

- Work on a branch from `main`, one subject each. Commit subjects follow Conventional Commits and say what is different for the user: `fix(browse): a list of links is read to its end`. The body says why.
- Do not add a `Co-Authored-By` trailer.
- Merge, push and release only when the owner asks. `scripts/release.sh` publishes to everyone.
