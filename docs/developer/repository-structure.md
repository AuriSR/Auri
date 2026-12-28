# Repository structure

This page says what is in each directory and each crate, and where something
new belongs.

## Directories

| Directory | What is in it |
|---|---|
| `crates/` | the Rust workspace, described below |
| `wine/` | the host and the hook library for Windows programs, in C, built by `wine/build.sh` |
| `eloquence/` | what builds Eloquence's languages, and Auri's changes to them, see [speech and sound](speech-and-sound.md#eloquence) |
| `java/` | the agent for Java programs, in Java and a little C, built by `java/build.sh` |
| `docs/user-guide/` | the user guide in English and Turkish, one page for each topic |
| `po/` | what Auri says in each language but English, see [Translating Auri](translating.md) |
| `docs/developer/` | this book |
| `e2e/` | end-to-end scenarios with real applications, see [testing](testing.md#end-to-end-scenarios) |
| `packaging/` | the desktop entries, service units, package recipes and the installer |
| `config/auri-inputd/` | what the key helper needs as a system service: unit, user, rules, policy |
| `scripts/` | releases, packages and checks |
| `.github/workflows/` | what runs on GitHub, see [CI and releases](ci-and-releases.md) |

`target/` holds everything that is built, also the Wine and Java parts and
Eloquence's languages, and `e2e/results/` what the last scenarios wrote.
Neither is in git.

## Crates

The program `auri` is put together from libraries that know nothing of each
other where they can avoid it. The arrows of dependency go one way: from the
programs, through the core, to the crates that only compute.

### Programs

- `auri`: the screen reader. `main.rs` reads the command line, `run.rs` puts
  the parts together, and the other modules connect them to the outside: the
  Wine and Java links, the settings, the add-ons, Remote Access.
- `auri-ui`: the menu, the settings and Auri's other windows, with GTK 4.
- `auri-inputd`: the key helper for Wayland sessions.

### The core

- `auri-core`: the state owner. It holds what the user is on and what was
  said about it, handles events and commands, and decides what is said. It
  knows the outside only through traits, so its tests need no desktop.
- `auri-rules`: turns a snapshot of an object into the fragments that are
  said and shown. Pure functions and tables.
- `auri-ax`: the model of an accessible object, its roles, states and events,
  and the trait `Provider` through which the core asks about them.
- `auri-text`: units of text, spelling, masking, changes of a selection.
- `auri-terminal`: what a terminal shows: tables, dialogs, bars, prompts.

### Connections to the system

- `auri-atspi`: the accessibility bus. The only crate that knows AT-SPI.
- `auri-input`, `auri-inputd-proto`: gestures, the key map, the X11 keyboard,
  and the client of the key helper with the protocol they share.
- `auri-speech`: the speech queue and the Speech Dispatcher client.
- `auri-espeak`, `auri-eloquence`: speech that Auri makes itself.
- `auri-eloquence-engine`, `auri-eloquence-turkish`: the engine of Eloquence,
  and Turkish for it.
- `auri-sound`: the audio output and Auri's sounds.
- `auri-braille`: what a display shows, liblouis's tables, BRLTTY.
- `auri-pronounce`: symbols, dictionaries, character names.
- `auri-math`: formulas, with MathCAT.
- `auri-remote`: NVDA's protocol for Remote Access, client and server.

### Settings, words, other programs

- `auri-config`: the settings, the files they are in, profiles.
- `auri-i18n`: every word Auri says, in English, and the languages of `po/`.
- `auri-protocol`, `auri-control`: the control protocol and its server.
- `auri-addons`: the add-ons that are installed, and running them.
- `auri-addon`: the library an add-on is written with.
- `auri-update`: newer versions of Auri found, downloaded and installed.
- `auri-agent`: Auri Agent: the conversation, the tools, the providers.
- `auri-testkit`: the accessibility tree in memory that tests use.

## Where something new belongs

- A role, a state or a relation that is read from the bus: `auri-ax` for its
  name, `auri-atspi` to read it, `auri-rules` for what is said of it.
- A command: the table in `auri-core`, see
  [adding a command](keyboard-input.md#adding-a-command-and-its-key).
- A setting: `auri-config`, see
  [configuration](configuration-and-localization.md).
- A sentence: `auri-i18n`, never a literal in the crate that says it.
- Something only one application does: a module named after what is odd about
  it, in the crate where it is dealt with, and a paragraph in
  [applications](applications.md).

Files stay under about 500 lines. A module that grows past that is usually
two; put the second beside it with a name that says what it does.
