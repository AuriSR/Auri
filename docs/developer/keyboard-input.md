# Keyboard input

This page covers how a key press becomes one of Auri's commands, under X11 and
under Wayland, and what keeps the keyboard usable when Auri fails. It ends
with the steps for adding a command and its key.

## The crates and modules

- `auri-input` turns keys into `InputEvent`s. It has one backend for X11
  (`x11`, the type `X11Backend`) and one that talks to the key helper
  (`helper`, the type `HelperBackend`). Gestures (`gesture`), the keymap
  (`keymap`), the user's changes to it (`user`) and the modifier (`modifier`)
  are shared by both and do no input or output.
- `auri-inputd-proto` is the protocol between Auri and the key helper.
- `auri-inputd` is the key helper: a small system service of its own.
- `crates/auri/src/keyboard.rs` owns the running backend and connects it to
  the rest of Auri. `session.rs` beside it decides, from the environment only,
  whether the session is X11 or Wayland.

`Session::detect` does not connect to an X server to find out, because on some
desktops that would start XWayland. `AURI_SESSION_TYPE` (`x11` or `wayland`)
overrides the answer.

## What a backend reports

A backend calls one function from its own key thread: `events::sink` in
`crates/auri/src/keyboard_events.rs`. When a key should silence speech, the
sink cancels the speech queue itself, because silence must not wait for a slow
application. Everything else goes to the state owner as a `UserInput` (see
[architecture](architecture.md#threads)).

A backend never reports which ordinary key was typed. It reports a `KeyClass`:
a caret movement and its unit, Backspace, Delete, "a key that types", an
application shortcut, and so on. That is enough to explain what the
application does next. There are two exceptions. `Typed` carries a character
meant for Auri itself, in browse mode or one of its lists. `TypedThrough`
carries one typed into the application; the state owner asks for these only in
web editors that do not report what is typed, and never in a hidden field.
Never write a key into a log, at any level.

## Gestures and the keymap

A `Gesture` is a set of modifiers and one key, with a stable text form such as
`auri+shift+tab`. The key is a keysym, lower-cased, and a keypad key is the
same key with Num Lock on and off. Where the layout is not Latin,
`naming_symbol` names a key by a Latin letter from another layout or level, so
letter commands work in a Cyrillic or Greek layout too. A key of a braille
display is a gesture too, written the way NVDA writes it: `br(brltty):fwinlt`.

A `Keymap` maps gestures to command identifiers and is immutable. The backends
look a chord up in it without asking the rest of Auri. The built-in bindings
are tables in `keymap.rs`, `keymap_review.rs`, `keymap_cursors.rs`,
`keymap_math.rs` and `keymap_resources.rs`: some shared, some for the desktop layout and some for the
laptop layout. Most are NVDA's keys. `RESERVED` lists keys that must stay
free.

### Groups of plain keys

Browse mode needs plain keys such as `h` and Down to be commands, but only
while it is on. Such keys live in groups, each a `KeyLayer`, which a bit mask
switches on and off. `user::LAYER_NAMES` lists them.

Four flags of a `KeyLayer` change how it behaves. With `characters`, the
group takes every key that types, bound or not, so that a stray letter does
not reach the page. With `exclusive`, no other group counts while it is on.
With `num_lock_off`, its keys are Auri's only while Num Lock is off. With
`front`, its keys come before those of every other group, also of an
`exclusive` one, and it takes no other key: the Resource Monitor's group is the
only one.

Any key that is not one of the Resource Monitor's ends its group. The X11
backend reports each key pressed before the command it runs, so it marks a key
of a group in front (`KeyClass::InFront`): the state owner hears only of its
command. Both backends switch such a group off themselves at the first key that
is not its own (`drop_front`), and before Auri types. The state owner follows
when it hears of the key. It may be waiting for a slow application by then, and
the letters typed meanwhile would be lost.

The state owner chooses the mask in `wanted_layers`
(`crates/auri-core/src/browse.rs`) and hands it over in `apply_layers`. The
bits are the constants of `auri_core::layers`, and they must stay in the order
of `Keymap::layers`; a test in `crates/auri/src/keyboard.rs` compares the two.
A thread of its own, `auri-layer`, makes the switch, so the state owner never
waits for the X server.

### The user's changes

`user.rs` lays the user's changes over the built-in keys. A change adds a
shortcut or takes a built-in one away, for one layout or for both. Shortcuts
that add-ons propose come between the built-in keys and the user's, and never
take a key that is in use. Only the groups in `EDITABLE_LAYERS` (`browse`,
`letters`, `review`) can be changed: the others hold the keys that Auri's
prompts and the way out of focus mode depend on. A plain shortcut for a review
command must be on the keypad, since a letter there would be lost in every
program. The changes are stored in `keymap.toml`; see
[configuration](configuration-and-localization.md#keymaptoml).

## The Auri modifier

`Modifier` is a state machine without a clock: the time is passed in. Holding
an Auri key makes every following key a chord. A bare press and release arms
the double press, and a second press within the window goes to the application
as the key's own function. A chord, or any other key in between, disarms it.
The window is the setting `keyboard.multiple_press_timeout`.

The machine also counts how often the same chord was typed in a row. The first
press runs its command at once with `repeat` 1, and a second press within the
window runs it again with 2. No command waits to see whether another press
follows. Keypad Insert is an Auri key only while Num Lock is off; otherwise it
types 0.

## The X11 backend

One thread, `auri-keys`, observes every key through XInput 2 raw events, which
arrive even while another program holds a grab. It grabs the Auri keys, so
that while one is held the X server sends every key to Auri alone, and the
keys of the groups that are on. It replays a grabbed key that belongs to the
application. Grabs end with the connection, so an Auri that crashed holds no
keys.

Some properties of the X server shape the code:

- A grab names an exact set of modifiers, and Num Lock and Caps Lock are
  modifiers. A key is therefore grabbed once for every combination of locks.
- A grab on one key takes the whole keyboard while that key is down. For a
  plain key, Auri gives the rest back at once, so another key pressed during
  the hold reaches the application.
- Taking the keyboard makes toolkits report that their window lost and
  regained the focus. Auri tells the state owner about each hold
  (`InputEvent::Modifier`) so that these reports are not announced.
- While another program holds the keyboard, as a GTK 3 menu or a screen locker
  does, Auri's grabs do not act and its commands do not run.

### The lock keys

NVDA says what a lock became as its key goes down, and so does Auri
(`x11/worker_locks.rs`). The X server switches a lock on at the press but off
only at the release, so asking it at the press gives the wrong answer, and
waiting for the release makes Auri late by the time the key is held. Auri
therefore follows the locks through the server's `XkbStateNotify` and knows at
the press what the lock was before. The release only checks it: Auri speaks
again if the lock became something else. When another modifier is held, the key
may have another meaning, and Auri waits for the release.

Under Wayland `helper/machine_locks.rs` does the same with the lock lights
that the key helper reports.

### Passing a key on

Some commands find out that the key was the application's after all: the
context menu key in browse mode, or Tab past the last element of a page. The
state owner then sends `KeyPass::Taken` with the time of the command, and
`x11/passing.rs` types the key again through the XTEST extension. It waits
until the user has let go of the key, because the server drops a press of a
key that is down. It holds the key for 20 ms, because Firefox ignores a press
that is released at once. And it gives up Auri's own grab of the key around
the typing, or the key would come straight back to Auri.

## Caps Lock

Under X11, grabbing Caps Lock does not stop it from locking, and remapping it
in the core protocol does not either. When Caps Lock is an Auri key,
`capslock.rs` removes the lock action from the XKB description, using
`xkbcomp`. A double press switches the lock through XKB instead.

A description read back after this change no longer contains the original, so
the original is written to `$XDG_RUNTIME_DIR/auri/keymap-<display>.xkb` before
anything is modified, and every restore uses that file. A property of the root
window, `_AURI_KEYMAP_OWNER`, names the process that made the change. It keeps
one Auri from undoing the change of another, and since it disappears with the
server, a file left from an earlier server is recognised.

The original comes back when Auri stops. If Auri is killed, a small second
process (`auri keymap-guardian`) sees its pipe close and restores it. Should
that fail too, the next start of Auri does it, or the user with
`auri recover`. If the user changes the layout while Auri runs,
`capslock::refresh` takes the new description as the original and neutralises
it again.

## Giving the keyboard back

Two things release every key without the help of the state owner:

- The emergency chord, both Shift keys and Escape, is recognised on the key
  thread itself. Under Wayland the key helper recognises it. Keys are captured
  again only when the user asks for that; code must never start them again by
  itself.
- The guardian thread (`keyboard_guard.rs`) watches the state owner's
  `Heartbeat`. After ten seconds without a beat, or twelve call timeouts if
  that is longer, it releases the keyboard. Auri goes on running, and says
  that its commands are off if the state owner recovers.

## Input help and capturing a key

`Keyboard::capture` holds the whole keyboard until one shortcut has been
pressed. The key runs nothing and reaches no application. The Input Gestures
window asks for a shortcut through the control protocol (`keymap_capture` in
`crates/auri/src/configure_keymap.rs`). Input help
(`crates/auri/src/input_help.rs`) captures one key after another and has the
state owner say each with the description of the command it would run.

## The key helper for Wayland

In a Wayland session no program sees the keys typed into another. Compositors
have an interface for screen readers, but GNOME Shell and others serve only
the owner of Orca's bus name, and Auri does not pretend to be another program.
The keys are therefore taken below the compositor. `auri-inputd` grabs the
seat's keyboards through evdev, asks Auri about each press, and types what is
not Auri's on a virtual keyboard made through uinput. The compositor reads
that one like any other keyboard.

Such a program can read everything typed on the machine, so it is small and
separate. Putting the user into the `input` group would give that power to
every program the user runs.

### The conversation

The module comment of `auri-inputd-proto` is the specification. In short:

1. Auri connects to `/run/auri-inputd/socket` and sends `Hello`. The helper
   checks the caller and answers `Welcome` or `Goodbye`.
2. Auri sends `Start`. The helper creates its virtual keyboard, gives the
   desktop a second to pick it up, and grabs each keyboard once none of its
   keys is down.
3. Each press arrives as `Key` and is answered with `Verdict`: keep or pass. A
   press not answered within 100 ms is passed on.
4. Auri sends something at least every half second. After two seconds of
   silence the helper lets go of everything.

Auri's side, `helper/machine.rs`, decides from what it already knows and never
waits. Since evdev gives key codes and not symbols, `helper/keyboard.rs`
compiles the layout in use with libxkbcommon, and
`crates/auri/src/layout_feed.rs` reads that layout from GNOME's or Plasma's
settings, or from the locale service elsewhere.

### Whom it serves, and when it lets go

The helper serves one client. `admission/login.rs` takes the caller's identity
from the socket, asks logind whether that user's session is the one in front
on `seat0`, and asks polkit about the action `org.auri.inputd.capture`. The
policy allows an active local session without a prompt, because a screen
reader has to work before a prompt can be read.

It lets go when the client is gone, silent or wrong, when the session is no
longer in front, before the machine sleeps, on the emergency chord, and when
its virtual keyboard fails. If its own loop stands still for a second while it
holds a keyboard, a watching thread (`service::Pulse`) ends the process, and
the kernel gives the keyboards back.

The helper also leaves some keyboards alone (`devices::classify`): one that is
a pointer as well, since its pointer would be dead, and one made by another
program, since two programs retyping each other's keys would never stop. Its
virtual keyboard has no joystick button, because udev lets every program of
the user read joysticks, and they could then read what is typed.

While the helper is not there, Auri asks for it every three seconds, so it may
be installed or restarted while Auri runs.

`config/auri-inputd` holds the systemd unit, a sysusers entry for its user,
the polkit policy, a udev rule that lets only this user write `/dev/uinput`,
and the entry that loads the `uinput` module. `scripts/install-auri-inputd.sh`
installs them. See also [security](security.md).

## Adding a command and its key

1. Add a row to the command table: `crates/auri-core/src/commands_table.rs`,
   `commands_table_more.rs` or `commands_table_math.rs`. The identifier is
   ASCII, dotted, and permanent, since users' files contain it. Name and
   description are English.
2. Run it: add an arm to `run_known_command` in
   `crates/auri-core/src/dispatch.rs`, or to the function that handles its
   family.
3. Give it a category. The first matching row of `CATEGORIES` in
   `commands_category.rs` decides; a new family needs a row of its own.
4. Write the files of the languages anew with
   `AURI_WRITE_CATALOGS=1 cargo test -p auri catalogs`, and add the Turkish
   name and description to `po/tr.po`. Use NVDA's Turkish words where NVDA has
   the command.
5. Bind it in the tables of `auri-input` for both layouts: in
   `COMMON_BINDINGS`, or in `DESKTOP_BINDINGS` and `LAPTOP_BINDINGS`. Use
   NVDA's key if it has one. A key name that is new needs a row in
   `crates/auri-i18n/src/keys.rs`.
6. Decide whether it may run on a lock screen (`SAFE` in `lock.rs`), on the
   login screen (`secure.rs`), and in on-demand speech mode
   (`speaks_on_demand` in `speech_ring.rs`).

The command then appears in the Input Gestures window by itself, with or
without a key. Commands that only the moving keys of a mode run are left out
of it (`moves_only`), as in NVDA. Last, write the list of commands in the user
guide again: `AURI_WRITE_GUIDE=1 cargo test -p auri guide_reference`.

Tests catch most omissions: a command without Turkish words or a category, a
key bound twice, reserved, without a name, or bound to no existing command.

## Tests

`crates/auri-input/tests/helper.rs` plays the helper on a socket, and
`crates/auri-inputd/tests/conversation.rs` runs the real server on a bench
device in place of keyboards (`bench.rs`, also the program
`auri-inputd-bench`). The X11 tests in `crates/auri-input/tests/x11.rs` inject
keys, so they skip themselves outside the isolated session of
`e2e/harness/session.sh`. The scenario `x11_backend` runs them there and expects
a fixed number to pass; raise it when you add one. `e2e/run.sh wayland` runs
whole scenarios in a headless Mutter with the bench helper. The real evdev and
uinput layer (`devices/seat.rs`) cannot be tested without taking a keyboard,
so it decides as little as possible. See [testing](testing.md).
