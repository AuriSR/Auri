# Architecture

This page covers the programs Auri consists of, the tasks and threads inside
the main one, how a focus change becomes speech and a key becomes a command,
and what happens when a part fails.

Everything Auri talks to can be slow or can hang: applications, the speech
server, the X server, its own windows. Most of the structure below exists so
that one of them hanging does not silence the rest.

## Processes

The main program is `auri`. It holds all screen reader state. The others are
separate because they need other rights, because they load code that may crash,
or because they must run somewhere else.

| Program | Started by | What it does |
|---|---|---|
| `auri` | the user, autostart, or `auri.service` | reads the screen, takes keys, speaks |
| `auri-ui` | `auri` | shows the menu, the settings and Auri's other windows |
| `auri-inputd` | systemd, as a system service | takes the keyboards in a Wayland session |
| `auri-espeak-voice` | `auri`, one for each message | turns text into sound with eSpeak NG's library |
| `auri-eloquence-voice` | `auri`, one for each message | the same with Eloquence |
| `auri-wine-host` | `auri`, inside a Wine prefix | reads Windows programs, answers in NVDA's place |
| Java agent | `auri`, inside a Java virtual machine | reads Swing and JavaFX programs |
| add-ons | `auri` | whatever their authors wrote |

`auri` also starts itself for two small jobs. `auri keymap-guardian` puts the
keyboard description back if Auri dies while Caps Lock is its key, and
`auri curtain-guard` makes the screen visible again if Auri dies while the
Screen Curtain is on. Both wait for a pipe from Auri to close, which happens
however Auri ends. `auri update` looks for a newer version, and downloads and
installs it, see [updates](updates.md).

What each is allowed to do:

- `auri` runs as the user and refuses to run as root.
- `auri-ui` holds no screen reader state. It asks the running Auri for
  everything it shows, over the [control socket](control-protocol.md), and
  sends changes back the same way. Auri lets it change settings because Auri
  started that very process: `Interface::is_ours` compares the process number
  and its start time, so a number that was reused is not trusted.
- `auri-inputd` has a system user of its own with access to the keyboards and
  `/dev/uinput`, and nothing else: no network, no home directories, no
  capabilities. It never runs as root and never logs a key. See
  [keyboard input](keyboard-input.md#the-key-helper-for-wayland).
- The two voice programs get a message on standard input and write sound to
  standard output. Auri kills them to stop speech.
- The Wine host and the Java agent live inside other programs' processes or
  prefixes. They reach Auri through a TCP port on the loopback, and each side
  proves that it knows a secret only the user can read. See [Wine](wine.md)
  and [Java](java.md).
- Add-ons run as the user, without a sandbox. What protects Auri from them is
  the protocol: they can only send messages, whose size and rate are limited.
  See [add-ons](add-ons.md).

A synthesizer is run by a program that speaks one message and ends. An engine such as Eloquence cannot be interrupted while it works on a
text, and may crash on one. Killing the process stops it at once, and a crash
costs one message instead of the screen reader.

## Where unsafe code lives

The workspace forbids `unsafe` (`unsafe_code = "forbid"` in the root
`Cargo.toml`, taken over by every crate). Code that needs it is C, and runs in
another process: the voice program in `crates/auri-espeak/helper`, the Wine
host and hook in `wine/`, and the native part of the Java agent in
`java/native`. If a feature needs a C library,
look for a Rust crate with a safe interface first, then for the library's own
command line program, and write a helper process last. Do not relax the lint.

## The state owner

One task inside `auri` owns all screen reader state: where the focus is, what
was said about it, the reading position, the modes. It is `Core` in the crate
`auri-core`, and its loop is `Core::run` in
`crates/auri-core/src/core_run.rs`. There are no locks around that state,
because nothing else touches it.

The loop takes one thing at a time from its sources: keys, requests of
programs, speech progress, braille keys, news from the computer, accessibility
events, and a dozen timers. The `select!` is `biased`, so the order of the
branches is their priority. Shutdown comes first, then what the user does,
then requests from programs, and accessibility events come after all of
these. Reading on (say all) is last. Requests have one exception to strict
priority: after serving one, the loop gives every other source a turn, because
a program can keep requests waiting without end.

While the state owner handles one thing it may wait for an application. Two
rules keep that harmless:

- A handler reads first and changes state afterwards. In `on_focus` everything
  up to the comment "Commit point" can be dropped half way without leaving a
  trace. Reading a focused object is raced against `EventQueue::focus_watch`,
  so newer focus ends it.
- Every question to an application has a deadline (see
  [accessibility bus](accessibility-bus.md#deadlines-and-hung-applications)).

Do not hold a decision across an `await` that something else could change, and
do not start a task that writes to core state. A task that has to run beside
the state owner sends its result through a channel, as OCR and Remote Access
do.

`Core` is generic over the trait `auri_ax::Provider`. In Auri the provider is
`java_provider::Sources`, which sends each question to the accessibility bus,
the Wine link or the Java link, depending on where the object is from. In
tests it is an in-memory tree.

## Threads

`main` builds a tokio runtime with two worker threads. The start-up code and
the state owner run on the main thread itself, inside `block_on`. The workers
run the tasks beside it:

- the drain, which empties the connection to the accessibility bus, and its
  supervisor, which connects again when the connection is lost;
- the speech queue (`auri_speech::spawn`), the only one that talks to a
  synthesizer;
- the control server and its sessions, the braille display, Remote Access,
  Auri Agent, the add-on host, the Wine and Java bridges, audio ducking.

Whatever blocks gets an operating system thread, because a blocked worker
would hold up half of the tasks above. The names show up in a debugger or in
`top -H`:

| Thread | Work |
|---|---|
| `auri-keys` | gets keys from the X server or the key helper and decides about each |
| `auri-layer`, `auri-pass` | take and give back plain keys; pass a key on |
| `auri-guardian` | releases the keyboard if the state owner hangs |
| `auri-sound` | plays Auri's sounds |
| `auri-speaks` | plays speech of the synthesizers in Auri itself |
| `auri-x11-windows`, `auri-x11-pointer`, `auri-pointer` | follow the active window and the pointer, on X11 and on sway |
| `auri-math`, `auri-math-move` | MathCAT, started for the first formula |
| `auri-curtain`, `auri-highlight` | Screen Curtain and Visual Highlight |

One-off blocking work, such as opening the audio output or running the program
that lists voices, goes through `tokio::task::spawn_blocking`.

## From a focus change to speech

1. The application sends `StateChanged` with `focused` on the accessibility
   bus. The drain in `auri-atspi` receives it, notes the arrival time, turns
   it into an `AxEvent` and pushes it into the `EventQueue`. It asks the
   application nothing.
2. The state owner pops the event. `on_focus` drops it if a newer focus event
   waits, if it repeats what was just presented, or if it is a known echo of
   the toolkit.
3. `resolve_focus` reads the object, the objects above it and its text, in
   parallel where the toolkit allows it. The result is a `Snapshot` and a list
   of ancestors.
4. `commit_focus` hands them to `auri_rules::present`, a pure function, which
   returns a `Presentation`: a list of typed fragments such as a name, a role
   or a state.
5. `say` renders the fragments in the user's language, writes the output log
   and hands the text to the speech queue, in the group of focus reports. An
   older focus report that has not been spoken yet is replaced.
6. The speech queue hands the text to the synthesizer.

[Events and presentation](events-and-presentation.md) follows steps 2 to 5 in
detail, [speech and sound](speech-and-sound.md) step 6.

## From a key to a command

1. The key thread sees the key. The keymap, held on that thread, says at once
   whether the key is Auri's. The decision never waits for the state owner,
   since every key of every program would wait with it.
2. If the key silences speech, the key thread calls `cancel_all` on the speech
   queue itself. Silence does not wait for the state owner either.
3. The key thread sends a `UserInput` to the state owner: a command's name, or
   only the kind of an ordinary key.
4. The state owner runs the command (`run_command` in
   `crates/auri-core/src/dispatch.rs`), after checking for the lock screen,
   secure mode and sleep mode.
5. The answer is spoken with the priority `Interrupt`.

Keys of a braille display and requests over the control socket end in the same
`run_command`. The commands themselves are listed in one table; see
[adding a command](keyboard-input.md#adding-a-command-and-its-key).

## Queues and their limits

Any queue something outside Auri can fill has a limit, and a rule for what
happens at it.

| Queue | Limit | When full |
|---|---|---|
| Signals read from the bus, waiting for the drain | 4096 | the bus connection waits |
| `EventQueue`, drain to state owner | 1024 | the least important event is dropped |
| Requests from programs | 64 | the program is told that Auri is busy |
| Commands to the speech queue | 256 | the utterance is dropped and logged |
| Utterances waiting to be spoken | 64 | the oldest of the lowest priority is dropped |
| Asks from add-ons | 256 | the add-on is told that Auri is busy |
| Messages to one add-on | 256 | further ones are dropped |

Keys travel over an unbounded channel. They arrive at the speed of a person,
and losing the release of a modifier would leave the state owner believing it
is still held.

The order in which `EventQueue` drops things is described in
[events and presentation](events-and-presentation.md#the-event-queue).

## Start-up

`crates/auri/src/run.rs` is the list of what is started, in order. The order
has reasons:

1. The settings are read. A setting that is wrong is replaced by its default
   and reported; it does not stop Auri.
2. The session is claimed: Auri takes the name `org.auri.Auri` on the session
   bus. The bus frees the name however Auri ends, so there is no stale lock.
3. Speech is connected. If nothing can speak, Auri ends here, because there is
   nothing it could do without a voice.
4. The accessibility bus is connected. Only now, if another Auri runs, it is
   ended (`Claimed::take_place`). Then come the keyboard and sounds.
5. Everything optional is attached to `Core` with its `with_…` functions. A
   part that is missing leaves a `Core` that works without it.
6. The control socket opens, and `auri-ui` is started hidden, so that the
   first menu opens as quickly as later ones.
7. The guardian starts, systemd and the desktop's session manager are told
   that Auri is ready, and the state owner's loop begins.

Without a synthesizer or without the accessibility bus Auri ends with an exit
code of its own (the `EXIT_` constants in `crates/auri/src/run.rs`). Every
other part may be missing.

If another Auri already runs, the new one takes its place, as a new NVDA does.
It does so only once it speaks and has the accessibility bus, the two things it
would end without. Otherwise it leaves the other one reading: a user often
starts Auri again because something is broken, and must not be left with none.
It asks the bus for the process that owns the name, opens a pidfd, asks again to
be sure the process number was not reused, sends SIGTERM, and after four seconds
SIGKILL. If Orca runs, Auri refuses to start unless `--alongside` was given.

## Shutdown

SIGTERM, SIGINT, the command `auri.quit` and the end of the session all end
the loop. "Auri exiting" is spoken, with 1.5 seconds to finish. Then add-ons,
the control socket, the interface, the keyboard, the volumes of other programs
and the accessibility bus are released, in that order. The runtime waits half
a second for tasks that are still blocked and then lets them go, because one
of them may be waiting for an application that never answers.

The key of `auri.quit` first opens the window with the exit options, if the
setting `general.show_exit_options` is on (`crates/auri-core/src/exit.rs`). That
window must never be what keeps a user from quitting. So Auri ends at once in
secure mode and without a control socket or an interface. The window tells that
it is shown (`interface.exit-shown`); if it did not within five seconds, for
whatever reason, the next press of the key ends Auri. A request through the
control socket is not asked back: it comes from `auri quit` or from that window
itself, and it also works while the screen is locked or an application is in
sleep mode.

## Restart

`auri.restart` does not end the loop. It starts a new Auri with the arguments of
this one, in a process group of its own, and that takes this one's place as
every second Auri does; if systemd started this very process as a service, its
unit is restarted (`crates/auri/src/restart.rs`). So an Auri that cannot start
leaves the old one reading. If the new one ends without
taking the place, the state owner gets `CoreRequest::NotRestarted` and says so.
Meanwhile another request does nothing.

The new Auri has 20 seconds, which it knows from its environment
(`AURI_TAKES_PLACE_BEFORE`); later it leaves the old one alone. If both still run
six seconds after that, the new one hangs. It is killed and the user is told.
Not earlier: it could be ending the old one at that moment, and the user would
have none.

systemd stops the old Auri before it starts the new one, so there the old one
cannot stay. An Auri that cannot speak or reach the accessibility bus is started
again because of `Restart=on-failure` in the unit, but not without end: systemd
gives up after five starts within ten seconds.

`auri.restart-debug` starts the new Auri in debug mode: with the option
`--debug-logging`, which a normal restart leaves out again. The arguments of a
systemd unit are fixed, so there the old Auri leaves a file in the runtime
directory, `start-in-debug-mode`. `systemctl` is stopped with the unit it was
asked to restart, so one that was ended by a signal has done its work. The new
Auri takes the file away as it starts, and one that is older than 20 seconds
counts for nothing.

In debug mode everything from the level `debug` on also goes to
`auri-debug.log` (`crates/auri/src/debug_log.rs`). A thread of its own finds
the folder, opens the file and writes, because a folder on a network may not
answer. Lines wait in a queue with a limit; how many were lost is written in
their place. At 20 MB the file becomes `auri-debug.old.log`. A fault in Auri is
logged with its place and how the program came there.

The log is made to be given to somebody else, so the rule for every log holds
here above all: no text of an application, nothing that was said or typed.
Events are logged through `EventKind::without_text`, speech by its number of
characters, programs by the name of their process, and settings by their keys.
What add-ons write may hold anything, so it has a target of its own
(`SAID_BY_ADD_ONS`) and stays out of the file.

NVDA's exit dialog can also restart it with add-ons disabled. Auri has
`--disable-addons` for that. In secure mode there is no restart, because that Auri ends with the greeter that started
it, and so would the new one.

## When a part fails

### An application hangs

One call misses its deadline, and further calls to that application fail at
once until it shows a sign of life. The user hears that it is not responding.

### The state owner hangs

It beats a `Heartbeat` on every turn of its loop, at least twice a second. The
guardian thread releases the keyboard when no beat came for ten seconds, or
for twelve call deadlines if that is longer. A stuck Auri must not hold keys
the user needs. Auri goes on running. When systemd started it,
`Notifier::keep_alive` stops feeding systemd's watchdog as soon as the beats
stop, and systemd starts Auri again.

### The accessibility bus goes away

Auri says so, forgets every object, and connects again, waiting half a second
at first and at most ten between tries. See
[losing the bus](accessibility-bus.md#losing-the-bus).

### Speech fails

A lost connection to the speech server is made again for the next message.
When a synthesizer in Auri itself brings three messages in a row to nothing,
Auri changes to another synthesizer and says which one failed.

### A helper fails

When `auri-ui` fails, the command that asked for a window reports it, and the
program is started again for the next time. Reading does not depend on it.

`auri-inputd` ends itself when its loop stood still for a second while it held
keyboards, and the kernel gives the keyboards back.

### Auri itself crashes

`auri.service` restarts it on failure. Its two guardian processes undo what
would otherwise stay: the changed Caps Lock and the black screen.
