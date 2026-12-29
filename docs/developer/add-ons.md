# Add-ons

This page covers how Auri runs add-ons: the crate authors write them with,
the host that starts them, the messages between the two, and the limits an
add-on is held to. How to write one is in
[Writing add-ons](writing-add-ons.md), and what the user sees of them in the
[user guide](../user-guide/en/add-ons.md#AddOns).

An add-on is a program. Auri starts it, speaks JSON with it over its standard
input and output, and ends it. NVDA loads add-ons into its own process; Auri
does not, for two reasons. Rust has no stable binary interface, so a library
would have to be built by the same compiler as Auri, and a fault or an endless
loop in it would take speech away from the user. A program of its own can
fail without Auri noticing more than a closed pipe.

The price is that every exchange crosses a process border. Commands and
reactions do not suffer from that. Changing how Auri describes an object
before it does so would, and add-ons cannot do it.

## The crates

| Where | What it holds |
|---|---|
| `crates/auri-addon` | What an author uses: `Addon`, `Command`, `Setting`, `Auri`. Also the messages both sides share (`proto`). |
| `crates/auri-addons` | Auri's side: bundles, the store on the disk, the processes, the host. |
| `crates/auri-control/src/addons.rs` | The border to the core: the trait `Addons` and the enum `AddonAsk`. |
| `crates/auri-core/src/addons*.rs` | What the core tells add-ons and does for them. |
| `crates/auri/src/addons_run.rs`, `configure_addons.rs`, `cli_addon.rs` | Starting the host, answering the Add-ons window, and `auri addon`. |
| `crates/auri-ui/src/addons*.rs`, `addon_dialog.rs` | The Add-ons window, installing, settings, and the windows in which an add-on asks something. |

`auri-addon` depends on nothing of Auri, only on `serde` and `serde_json`.
`auri addon new` and `auri addon sdk` copy its source into the author's
project, so that an add-on builds without the network. The files are embedded
in the binary by the constant `SDK` in `cli_addon.rs`: a new source file in
the crate must be added there, and a new dependency in
`addon_sdk_cargo.toml`.

`auri-addons` knows nothing of the core. The core knows the add-ons only
through `Addons`, and tests replace that with a keeper that records.

## Life of an add-on

A bundle (`*.auri-addon`) is a zip archive with the manifest `addon.toml`,
the program in `bin/<processor>/addon`, `doc/` and `data/`. `bundle.rs` trusts
nothing in it. Before a file is written, the whole archive is checked: no
links, no path that leaves the directory, at most 2,000 files and 256 MiB.
Sizes are counted again while unpacking, because the archive may lie about
them. Only files in `bin/` become executable.

`Store` keeps the add-ons beside the configuration file:

- `addons/<id>/` is the add-on as installed. It is unpacked under a hidden
  name and then renamed, so it is there whole or not at all. `Store::clean`
  puts the old version back when an update was cut short.
- `addons-data/<id>/` belongs to the add-on and survives updates.
- `addons-state.toml` holds which add-ons are disabled, and their settings.

Auri and `auri addon` may change the store at the same moment. Whoever changes
it holds a file lock on `addons/`. The command line changes the disk and then
calls `addons.rescan` on the running Auri.

`Host` (`host.rs`) keeps the processes in step with the store. `reconcile`
compares what is installed and enabled with what runs, ends what should not
run, and starts the rest at the same time, so that a slow add-on delays no
other. An add-on counts as changed when its directory is another one (device
and inode), which lets `auri addon dev` reinstall the same version.

At the start the host sends `initialize` with the language, the directories
and the user's settings. The add-on answers with a `Registration`: its
commands, the events it wants, its settings, and whether it filters speech.
`process::check` refuses one that declares impossible or excessive things.
After that `Running::listen` opens the gate, and what the add-on sends is
handled.

An add-on that fails is not started again by itself. The user hears once that
it stopped, its commands answer that it is not running, and enabling or
reinstalling tries again. A rescan retries it only ten seconds after the
failure or when it was installed anew: any program of the user may ask for a
rescan, and could otherwise make Auri announce a broken add-on without end.

When the language changes, every add-on is started again, because the names of
commands and settings are given at registration.

## Messages

One line is one JSON-RPC 2.0 message of at most 64 KiB (`proto::MAX_LINE`).
Both sides send requests and notifications. The names are the constants in
`proto::method`, the contents the types in `proto/asks.rs`, `events.rs` and
`things.rs`.

`proto::API` is the version of the interface. Within a version, only add:
new methods, new optional fields. Both sides ignore fields they do not know.
Raise the number when an old add-on would misbehave with the new Auri, and
`API_BACK_COMPAT_TO` when Auri stops running old ones.

To add something an add-on can ask for:

1. add the method and its types to `proto`, and a method on `Auri` in the
   crate;
2. add a variant to `AddonAsk`;
3. handle it in `Inner::reach` (`host_reach.rs`), with the permission it
   needs;
4. answer it in the core, in `addons_reach.rs`;
5. extend `examples/test-addon.rs` and the host's tests.

## Permissions

The manifest lists permissions, and the user reads them before installing.
They limit what Auri tells the add-on and does for it. They are not a sandbox:
the add-on runs with the user's rights and can open files and connections like
any program. The question before installing says so. Do not describe
permissions as protection against a malicious add-on.

The host checks every request and every event against the manifest
(`Manifest::allows`) before the core sees it. The core adds the rules that
depend on what is on the screen:

- While the screen is locked, or the application in focus is in sleep mode,
  add-ons are told nothing and get no answer about the screen
  (`hidden_from_addons`).
- The value of a field that may hold a password is never sent, and its text
  is refused.
- `auri.quit`, `auri.restart`, `app.sleep` and `screen-curtain.toggle` cannot be
  run by an add-on (`NOT_FOR_ADDONS`), because the last two decide what others
  may see.
- An add-on cannot run the command of an add-on.
- Settings under `remote.`, `screen_curtain.` and `update.` are closed
  (`closed_setting`).

A new event or answer that carries something from the screen has to pass
through `addons_tell` or `addon_node`, which apply the first rule.

## What the core does

The host is called from the core's own task and must answer at once. It puts
messages into bounded queues and never waits for an add-on. What add-ons ask
comes back as `AddonAsk`, one wake of the core's loop each (see
[architecture](architecture.md)).

After every wake, `addons_sync` compares the application, the window and the
focused object with what the add-ons were told last and sends the
differences. The focus is told only after Auri has presented it, since its
name and role are not known before. Other events are sent where they happen,
through `addons_tell`. The closure given to it runs only when an add-on
listens, so an event nobody wants costs nothing.

Objects are named by numbers (`Handles`), never by bus names or paths. The
core remembers 4,096 of them. When there are more, it forgets all, and a
number is never used twice.

Speech needs care because it could run in circles. What an add-on says, and
what a command says that an add-on ran, is not reported to add-ons and not
filtered (the flag `speaking`).

### The speech filter

An add-on with `on_speech` is asked before each utterance, and there the core
does wait. The bound is 50 milliseconds for each add-on. After three missed
answers in a row it is not asked for ten seconds (`Asking`). An answer may
replace the text or silence it, except in continuous reading, whose progress
depends on the marks in the text.

Rules set with `set_speech_rules` cost no wait. They become a dictionary layer
in the pronouncer, applied before the user's own dictionaries.

### Holding the keyboard

`keys.hold` uses the same capture as input help. Every key goes to one add-on,
and Escape always ends it, whatever the add-on does. So do the lock screen and
the end of the add-on's process.

## Keys and windows

The commands of add-ons are named `addon:<add-on>:<command>` and are not in
the table of Auri's commands. A key that an add-on proposes is bound only when
it holds the Auri key and nothing else uses it (`effective_with` in
`auri-input/src/user.rs`). The user's shortcuts come first. They are removed
with the add-on.

Questions an add-on asks the user wait in the host, eight at most, until
Auri's interface fetches them with `addons.dialog`. The answer comes back as a
message with the tag the add-on gave. The add-on never waits in a request for
a person, because its loop would stand still meanwhile.

## Limits

Everything an add-on sends is bounded, so that a faulty one cannot use up
Auri's time or memory.

| What | Limit | Where |
|---|---|---|
| Answer to `initialize` | 5 seconds | `process::GREETING_WAIT` |
| Lines | 200 a second | `process::RATE` |
| One text to say or show in braille | 4,000 characters | `host_serve::MAX_SAID` |
| One tone | 2 seconds | `host_serve::MAX_TONE_MS` |
| All settings together | 16 KiB | `host_serve::MAX_SETTINGS` |
| Text in one answer | 8,000 characters | `MOST_TEXT` in `addons_reach.rs` |
| Speech rules | 500 | `host_reach::MOST_RULES` |
| Time to end | half a second | `process::STOP_GRACE` |
| A task at installing or removing | 20 seconds | `tasks::TASK_WAIT` |

A question among lines that come too fast is answered `busy`, so that the
add-on does not wait for nothing. The end of standard output ends the add-on:
one that can no longer speak to Auri would otherwise be listed as running.

## Which directories are trusted

`Store::own` (`trust.rs`) decides whether programs may be run from the store.
The directories must belong to the user, nobody else may be able to write to
them, and no one may be able to replace a directory on the way to them. It is
asked every time the store is read or changed, not once at the start. A group
may write only when it is the user's private group.

There are no add-ons in safe mode or on the login screen, where Auri runs
without its files. `--disable-addons` runs none but still opens the Add-ons
window, so that a harmful one can be removed.

## Tests

- `crates/auri-addon/src/tests.rs`: the author's crate over two pipes, with
  handlers that panic and messages that are too long.
- `host_tests.rs` and `host_reach_tests.rs`: real processes, started from
  `examples/test-addon.rs`, among them ones that hang, flood or crash.
- The modules of `auri-addons`: bundles, the store, trust, and the project
  that `auri addon new` lays out.
- `addons.rs` and `addons_reach.rs` in the tests of `auri-core`: what the core
  tells and refuses, with a recording keeper.
- `crates/auri/src/configure_addons_tests.rs` and
  `crates/auri-ui/src/addons_tests.rs`: the methods and the windows.
- The scenario `ui_addons` (`e2e/scenarios/interface.sh`): the sample in
  `e2e/fixtures/addon_greeter` is packed, installed through the window, used
  and removed.
