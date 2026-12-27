# Writing add-ons

This page is for people who write add-ons for Auri. It covers the project, the
manifest, everything an add-on can ask of Auri, and the file you share. How
Auri runs add-ons on its side is in [Add-ons](add-ons.md).

An add-on is a program written in Rust with the `auri-addon` crate, which
comes with Auri. Auri starts the program and tells it when one of its commands
is run or when something it listens for happens. The add-on answers by asking
Auri to speak, to say what is on the screen, to press a key, and so on. It
gets what its manifest asked to be allowed, and nothing more. You need Rust
1.92 or later with its `cargo` command, and nothing else.

## Your first add-on

```sh
auri addon new my-addon --name "My add-on"
cd my-addon
auri addon dev
```

`auri addon new` makes a project: `Cargo.toml`, the manifest `addon.toml`,
`src/main.rs` with a sample command, `doc/en/readme.md`, and the source of the
`auri-addon` crate, so that the project builds without the network.
`auri addon dev` builds the add-on and installs it, and a running Auri starts
it at once. Press Auri+Control+Shift+H and the sample says hello.

The sample, without its description, is this:

```rust
use auri_addon::{Addon, Command};

fn main() -> std::process::ExitCode {
    // The state of the add-on: here, how often its command was run.
    Addon::new(0u32)
        .command(Command::new("hello", "Say hello").gesture("auri+control+shift+h"), |times, auri, _press| {
            *times += 1;
            auri.say(&format!("Hello from {}, {}", "My add-on", times));
        })
        .run()
}
```

`Addon::new` takes the state of the add-on, any value of yours. Every handler
is given the state, then `auri`, through which the add-on asks things of Auri.
`run` talks with Auri until Auri ends the add-on. A panic in a handler is
written to the log, and the add-on goes on.

Never print to standard output, which belongs to the conversation with Auri.
Use `auri.log("...")` or standard error, which go into Auri's log when it runs
with `--log-level info`. Of a flood on standard error only a part is kept.

## The manifest

`addon.toml` describes the add-on:

```toml
id = "my-addon"
name = "My add-on"
version = "1.0.0"
description = "What it does, in a sentence."
author = "Your name"
url = "https://example.org/my-addon"
doc = "readme.md"
permissions = ["screen"]
minimum_auri_version = "0.1.0"
changelog = "What is new in this version."

[locale.tr]
name = "Eklentim"
description = "Ne yaptığı, bir cümleyle."
```

`id`, `name` and `version` are required. `id` names the add-on in its files
and to Auri: lower-case letters, digits and hyphens, at most 48 characters. It
never changes. `name` is what the user is told. `version` is one to four
numbers joined by dots. `minimum_auri_version` is the oldest Auri the add-on
runs with. `api` is the version of the add-on interface, and 1 when it is left
out. `install_tasks` is explained in
[Installing and removing](#installing-and-removing).

## Commands

`Command::new(id, name)` makes a command. `.description(...)` says what it
does, for input help and Input Gestures.

- `.gesture("auri+control+shift+h")` proposes a key. It must include the Auri
  key, written `auri`. Auri binds it only when nothing else has it, and the
  user can change it.
- `.in_app("firefox")` makes the command work in that program only, by the
  name Auri says for it. Capitals do not matter. It can be given repeatedly.
- `.name_in("tr", ...)` and `.description_in("tr", ...)` give the words in
  another language.

The handler is given `press.repeat`: 1 for a single press, 2 for a double one.

## Reacting to what happens

| Method | When the handler runs | Permission |
|---|---|---|
| `on_focus` | The focus moved; the handler gets the object that has it. `on_focus_in(&["app"], ...)` for certain programs. | `screen` |
| `on_window` | Another window is active; its title and the name of its program. | `screen` |
| `on_application` | Another program is active; its name. | `screen` |
| `on_spoken` | Auri said something; the text. Not for what add-ons say. | `speech` |
| `on_changed` | The object with the focus changed while it kept the focus; the object, and what changed: `name`, `value`, `states`, `description`. `on_changed_in` for certain programs. | `screen` |
| `on_caret` | The caret moved in the text with the focus; the character it is before. | `screen` |
| `on_selection` | Other text is selected; where the selection starts and ends. | `screen` |
| `on_announcement` | Something came up to be read; its words, and `alert`, `notification` or `live`. | `screen` |
| `on_mode` | Browse mode was switched on or off on a page. | `screen` |
| `on_typed` | The user typed something into a text; never what goes into a password field. | `keys` |
| `on_key` | A key was pressed while the add-on holds the keyboard. | `keys` |
| `on_lock` | The screen was locked, or unlocked. | none |
| `on_configured` | Auri's settings changed, or another configuration profile is in use. | none |
| `on_settings` | The user changed the settings of the add-on. | none |
| `on_answer` | The user answered a window the add-on asked for. | none |
| `on_wake` | The add-on woke itself: a timer ran out, or one of its threads has something. | none |
| `on_start`, `on_stop` | The add-on started; Auri is ending it. | none |

An object has a `name`, a `role` such as `button` or `check-box`, its
`states`, and when known its `value`, `description`, `application`, `level`,
`position`, `shortcut` and `bounds`. `children` says how many objects it
holds. The value of a field that may hold a password is never given.

While the screen is locked, and in a program Auri sleeps in, an add-on is told
nothing but the lock itself. With `on_spoken`, the name of the program the
user is in comes only to an add-on that also has `screen`.

An add-on has half a second to end. What it asks of Auri in `on_stop` is
refused, so keep what must be remembered when it changes, not at the end.

## Speaking, braille and sounds

- `auri.say(text)` says the text after what is being said.
  `auri.say_now(text)` interrupts speech first, and `auri.say_with(text,
  SayPriority::Next)` waits only for the sentence being said.
- `auri.stop_speech()` silences speech.
- `auri.braille(text)` shows a message on the braille display.
- `auri.beep(hz, ms)` plays a tone, from 20 to 20000 Hz, up to 2 seconds.
  `auri.beep_at(hz, ms, volume)` takes a loudness from 0 to 1; 0.5 is as loud
  as Auri's own tones.
- `auri.show_message(title, text)` shows a text in a window to read at
  leisure, and answers `false` when no window can be shown.
- `auri.clipboard()` and `auri.set_clipboard(text)` need `clipboard`.
- `auri.run_command("read.time")` runs one of Auri's commands and needs
  `commands`. `auri command list` shows them. No add-on can run the command
  that exits Auri, sleep mode, the screen curtain or a command of an add-on.
  What the command says is not passed to `on_spoken`.

What Auri refuses comes back as an error: the add-on is not allowed, or the
thing is not available now. A question that gets no answer within five seconds
fails with `Error::Lost`. A message to Auri holds at most 64 KiB. A longer
question fails with `Error::TooLong`; a longer text to say, show or log is not
sent, and a line in Auri's log says so.

In the speech mode "on-demand" Auri speaks only the answer to a key. What an
add-on says within three seconds after one of its commands is such an answer,
once. What it says by itself is not spoken in that mode.

## Objects, text and actions

With `screen` an add-on can go from an object to those around it, as NVDA's
object navigation does.

- `auri.focus()`, `auri.navigator()` and `auri.window()` give an object to
  start from: the one with the focus, the one the review keys, the Auri Cursor
  or browse mode are on, and the window in front.
- `auri.parent(&object)`, `auri.first_child(&object)`,
  `auri.last_child(&object)`, `auri.next(&object)` and
  `auri.previous(&object)` go around it. `auri.children(&object)` gives all it
  holds, up to 2000.
- `auri.text(Some(&object), TextPart::Line)` reads the text of an object at
  its caret: `Character`, `Word`, `Line`, `Paragraph`, `Selection` or `All`.
  `None` in place of the object means the one with the focus. With the text
  come the caret, the length of the whole text and what is selected.
  `auri.text_at(..., at)` reads at another character, `auri.text_range(...,
  start, end)` a stretch. One answer holds at most 8000 characters.

Every call that gives one object also gives its `bounds`, where it is on the
screen in pixels, when its program tells; `auri.children` does not. Under
Wayland most programs do not know where they are. A password field never
gives its text.

With `control` an add-on can act. Each call answers `false` when the program
did not do it.

- `auri.activate(&object)` does what Enter or a click does;
  `auri.focus_on(&object)` moves the focus to it; `auri.scroll_to(&object)`
  brings it into view; `auri.open_menu(&object)` opens its context menu.
- `auri.set_caret(Some(&object), offset)` moves the caret, and
  `auri.insert_text(Some(&object), text)` writes at the caret.

An object stays usable while Auri remembers it. Auri remembers 4096 objects
for all add-ons together and forgets them all when there are more. Asking
about a forgotten object gives nothing; start again from the focus.

```rust
// Press the button "Save" of the window in front.
fn save(auri: &auri_addon::Auri) -> Result<bool, auri_addon::Error> {
    let mut left: Vec<_> = auri.window()?.into_iter().collect();
    while let Some(object) = left.pop() {
        if object.role == "button" && object.name == "Save" {
            return auri.activate(&object);
        }
        left.extend(auri.children(&object)?);
    }
    Ok(false)
}
```

## The keyboard

These need `keys`.

- `auri.send_key("control+t")` presses a key for the user, as if it were
  typed. Keys are written as in Input Gestures: `enter`, `shift+tab`,
  `alt+f4`. The Auri key cannot be sent; use `auri.run_command`.
- `auri.type_text(text)` types up to 2000 characters into what has the focus.
- `auri.hold_keys()` takes the keyboard, for commands of two keys: a first
  key, then a letter that says what to do. Every key the user presses comes to
  `on_key`, written like `k`, `shift+j` or `auri+f2`, and neither Auri nor the
  program acts on it. `auri.release_keys()` gives it back.

Escape always gives the keyboard back, and the add-on is told of it. The lock
screen and the end of the add-on give it back too. `hold_keys` answers `false`
while another add-on holds the keyboard or input help is on.

## Asking the user

- `auri.ask_question(tag, title, text, &["Yes", "No"])` asks a question with
  up to six buttons.
- `auri.ask_text(tag, title, text, value)` asks for a line of text, which
  starts as `value`. `auri.ask_secret(tag, title, text)` hides what is typed.
- `auri.ask_choice(tag, title, text, &items)` offers up to 500 items.

None of them waits for the user. Each answers `true` when the window is shown,
and what the user answered comes later to `on_answer`, with the `tag` the
add-on gave to tell its windows apart:

```rust
.on_answer(|_, auri, answer| {
    if answer.tag == "clear" && answer.button == Some(0) {
        auri.say("Cleared");
    }
})
```

`answer.button` is the place of the button pressed, `answer.text` the text
entered, `answer.item` the place of the item chosen. `answer.cancelled()` is
true when the user closed the window. The windows are Auri's own, and their
titles name the add-on. While the screen is locked no window is shown.

## Changing what Auri says

These need `speech`. `auri.set_speech_rules(&[...])` has Auri say things
otherwise, as a speech dictionary does:

```rust
auri.set_speech_rules(&[
    SpeechRule::word("btn", "button"),
    SpeechRule::anywhere("->", " to "),
    SpeechRule::regex(r"(\d+)x(\d+)", r"\1 by \2"),
])?;
```

The rules are applied to everything Auri says, before the user's own
dictionaries, for as long as the add-on runs. `.case_sensitive()` makes a rule
match only where capitals are as written. A new list, of at most 500 rules,
replaces the one before; an empty one takes the rules away. When one of them
is no valid pattern, none is taken and the answer is `false`.

`on_speech` is for what rules cannot do. Auri asks the add-on about each thing
it is about to say:

```rust
.on_speech(|_, _, text| match text {
    t if t.starts_with("Loading") => Speech::Silence,
    t if t.contains("%") => Speech::Replace(t.replace("%", " percent")),
    _ => Speech::Keep,
})
```

Auri waits 50 milliseconds for the answer and then says the text as it was. An
add-on that is too slow three times in a row is not asked for ten seconds. Do
not ask Auri anything in this handler. Continuous reading can be changed but
not silenced. A changed text loses the voice changes for other languages in
it. What add-ons say themselves is not passed through.

## Auri's settings and state

- `auri.status()` says how Auri works now: `browse_mode` (on, off, or none
  when there is no page), `speech_mode` (`talk`, `beeps`, `on-demand` or
  `off`), `braille_cells` and `language`. It needs no permission.
- `auri.auri_setting("speech.rate")` reads one of Auri's own settings, by the
  name `auri config show` has for it. Needs `settings`.
- `auri.set_auri_setting("speech.rate", 60)` changes one as the settings
  window would: it is in force at once, and kept. Needs `settings`.

The settings of Remote Access and of the screen curtain are closed to add-ons.

## Timers and threads

The handlers of an add-on run one after another, on one thread, and each
should return soon. For work that takes time, start a thread and let it wake
the add-on when it has something. `auri` can be cloned and used from any
thread.

```rust
.command(Command::new("fetch", "Fetch the weather"), |_, auri, _| {
    let auri = auri.clone();
    std::thread::spawn(move || {
        // ... the slow work ...
        auri.wake("weather");
    });
})
.on_wake(|_, auri, tag| auri.say(&format!("Ready: {tag}")))
```

`auri.wake_after(Duration::from_secs(60), "tick")` wakes the add-on after a
while. Ask again in the handler for something that repeats.

## Settings of the add-on

```rust
.setting(Setting::text("greeting", "Greeting", "Hello").description("What is said first."))
.setting(Setting::toggle("loud", "Say it loudly", false))
.setting(Setting::number("times", "How many times", 1, 5, 1))
.setting(Setting::decimal("gap", "Seconds between", 0.0, 2.0, 1, 0.5))
.setting(Setting::choice("style", "Style", &[("short", "Short"), ("long", "Long")], "short"))
```

Auri makes the settings window, checks the values and keeps them. A number
takes its smallest and largest value and the default; a decimal also takes how
many places there are after the point. A changed decimal is in force only
until the add-on is started again, because Auri does not write numbers with a
point to its file. Use a whole number, such as tenths, for one that must stay.

Read settings with `auri.setting_text(key)`, `setting_on`, `setting_number`
and `setting_decimal`. `auri.set_setting(key, value)` changes one from the
add-on, for example to remember something between runs. For more,
`auri.data_dir()` is a directory of the add-on's own, which only the user can
read. It stays when the add-on is updated, and goes when it is removed.

## Permissions

List in `permissions` what the add-on needs, and no more: the user reads the
list before installing.

| Permission | What it allows |
|---|---|
| `screen` | To be told what has the focus and what changes there, which window and program the user is in, and to read the objects of the window and their text. |
| `speech` | To be told everything Auri says, which includes what is on the screen as Auri reads it, and to change how it is said. |
| `clipboard` | To read and change the clipboard. |
| `commands` | To run Auri's commands. |
| `control` | To activate objects, move the focus and the caret, and write into text. |
| `keys` | To be told what the user types, to press keys for the user, and to hold the keyboard. |
| `settings` | To read and change Auri's settings. |

Speaking, braille, tones, messages, windows that ask something, timers, the
add-on's own commands, its settings and its own directory need no permission.
A request without its permission is refused with the error `denied`. An event
without its permission never comes, and nothing says so.

## Translating an add-on

`auri.language()` is the language of Auri's words, `en` or `tr`.
`auri.tr("Hello", &[("tr", "Merhaba")])` picks the words for it. Names of
commands and settings are translated with `name_in`, `description_in`,
`label_in` and `choice_in`, the name and the description of the add-on in
`[locale.tr]` of the manifest. When the user changes Auri's language, Auri
starts the add-on anew.

## Documentation

Put the documentation in `doc/LANGUAGE/`, under the file name the manifest
gives as `doc`: `doc/en/readme.md`, `doc/tr/readme.md`. The Help button shows
the one in Auri's language, or the English one. A file ending in `.html` opens
in the web browser; any other is shown as text in a window of Auri, or in the
desktop's program for it when it is longer than 16,384 characters. Other files
the add-on needs go into `data/`. `auri.dir()` is where it is installed.

## Trying, packing and sharing

| Command | Description |
|---|---|
| `auri addon new DIR` | Makes a project. `--id` and `--name` give the identifier and the name. |
| `auri addon dev` | Builds the project in this directory and installs it, for trying it out. A running Auri ends the version it runs and starts the new one, also when the version number is the same. |
| `auri addon pack` | Builds it and makes the file to share, `ID-VERSION.auri-addon`. `--out FILE` says where, `--no-build` takes what was built before. |
| `auri addon sdk` | Brings the `auri-addon` crate in the project up to date with this Auri. |

The file holds the program only for the kind of processor it was built on.

To try a command that has no key, start Auri with `--automation control` and
run `auri command run addon:ID:COMMAND` in a terminal.

## Installing and removing

With `install_tasks = true` in the manifest, Auri runs the program once when
the add-on was installed or updated, before it is started, and once before it
is removed. The handlers are `on_install` and `on_uninstall`. Both are given
the state and an `Installing` with `dir`, where the add-on is installed, and
`data_dir`, its own directory. This is the place to bring over what an older
version kept, and to take away what the add-on put elsewhere. There is no Auri
to talk to in these runs, and the program has 20 seconds. `auri addon dev`
runs the install task each time.

## What an add-on cannot do

An add-on brings no speech synthesizer and no braille display driver. It
cannot change how Auri describes an object, as NVDA's overlay classes do, only
what is said, by `on_speech`. It cannot write braille cells, only show a
message on the display. Through Auri it plays tones, not sound files. It
cannot move the mouse pointer or add to Auri's menu. There is no catalogue to
install from; an add-on is a file its author shares.

Some limits keep Auri working whatever an add-on does. A text to say holds
4000 characters. An add-on can send 200 messages in a second, and a question
among those that come too fast fails with the error `busy`. All its settings
together hold at most 16 KiB, and one text setting 1000 characters. An add-on
that does not answer within five seconds of its start is not run. One that
stopped is not started again until the user enables it or installs it anew.
