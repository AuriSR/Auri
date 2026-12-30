# Configuration and localization

This page covers Auri's settings and its words: the table that defines every
setting, the files they are stored in, configuration profiles, how a change
takes effect at once, and how messages are written, in English and in the languages Auri is translated into. It
ends with the steps for adding a setting.

`auri-config` knows what a setting may hold and how the files are read and
written. It does not know what a setting is for. `auri-i18n` holds Auri's
words. The code in `crates/auri/src/configure.rs`, and in the `configure_*.rs`
files beside it, connects the settings to the parts of Auri that use them.

## One row for each setting

Every setting is one `Spec` in `crates/auri-config/src/schema_table.rs` (or in
`schema_math.rs` and `schema_eloquence.rs`): its key, its kind, its default
and an English description. The key is `section.name`, ASCII, and never
changes once published, because it is in users' files.

These are made from the table, so none of them can disagree with it:

- the validation of a value, whether it comes from a file or a window
  (`check`);
- the output of `auri config default`, a complete file with every description;
- the settings window, which asks Auri to describe its settings
  (`config.describe`) and builds the control each `Kind` needs;
- the settings chapter of the user guide, written by
  `crates/auri/src/guide_reference.rs`.

`Kind::Word` accepts only ASCII letters, digits and `-_.`, and `Kind::Name`
one line without control characters. The values go to other programs, for
example to Speech Dispatcher, where a line break could smuggle in a command.
`Kind::Kept` is for things Auri remembers for itself; no window shows it.

`Settings` is the same set as a struct with typed fields. `settings_from.rs`
builds it from the values, and `Settings::value` goes the other way.

A setting that is removed goes into `REMOVED` in `schema.rs`. Files that still
contain it then cause no warning, and the next save takes it out. If something
replaces it, `parse` in `load.rs` translates the old value.

## The files

All files are in `$XDG_CONFIG_HOME/auri`, or `~/.config/auri`:

- `config.toml` holds the settings that differ from the defaults.
- `keymap.toml` holds the changes to the keys.
- `profiles/<name>.toml` and `profile-triggers.toml` hold the profiles.
- `dictionaries/` and `symbols-<language>.dic` hold pronunciation; see [speech
  and sound](speech-and-sound.md#pronunciation).

One rule governs reading: nothing in a file may keep Auri from starting and
speaking. The user may not be able to repair the file without Auri.

- A bad value costs only its own setting, which keeps its default.
- An unknown setting is ignored, and a file from a newer Auri is read as far
  as it is understood.
- A file that is not TOML is renamed to `config.toml.broken-<time>`, never
  deleted, and the defaults apply.

Auri says at the start, in one sentence, that something was wrong.
`auri config check` lists the problems, and `auri config show` prints every
value and whether the file sets it. With `--safe-mode` Auri reads no
configuration file at all.

Writing follows rules of its own (`write.rs`). A save changes only the
settings that were changed, in the text of the file as it is at that moment.
Comments, order, unknown settings and edits made by hand while Auri runs all
stay. The new text is written beside the file and moved into place. If the
path is a symbolic link, the file it leads to is written. A file Auri would
refuse to read is never overwritten.

After a clean read, a copy goes to
`$XDG_STATE_HOME/auri/config.last-good.toml`. Auri does not load it by itself;
it is there for the user.

### keymap.toml

This file holds changes, not the whole keymap: `[[bind]]` entries add a key
and `[[unbind]]` entries take a built-in one away. A key that a later version
adds therefore still reaches the user. `keymap_file.rs` knows only the shape
of the file. `auri-input` decides whether an entry makes sense, and
`crates/auri/src/configure_keymap.rs` keeps those it does not understand in
the file. See [keyboard input](keyboard-input.md#the-users-changes).

## Profiles

A profile is a file with some settings, laid over the normal configuration.
The rules are NVDA's, and `profiles.rs` with its two parts
(`profile_manage.rs`, `profile_triggers.rs`) implements them in memory.

The settings in force come from a stack. The normal configuration is at the
bottom, above it are the profiles that triggers activated, in the order they
were entered, and at the top at most one profile the user activated by hand. A
value comes from the highest profile that holds it.

A change goes into the profile on top. A profile also stores a value that
equals the default, since that value may undo one from a profile below. A
change to the value already in force is written nowhere.

There are two kinds of trigger: an application that gets the focus, named as
on the accessibility bus, and a say all. The state owner reports both
(`crates/auri-core/src/profile_switch.rs`) and receives the new settings
before it says anything, so the first word in the new application is spoken
with its voice. While one of Auri's own windows has the focus, triggers wait.
Otherwise opening the settings window would switch away from the profile the
user wants to edit.

`is_base_only` names what a profile can never hold: the sections `general`,
`update`, `remote`, `screen_curtain` and `agent`, and a few single keys. Among those are
the Auri keys and whether keys are captured. A profile that switched the
keyboard off would leave no key to get out of it.

## How a change takes effect

There is no "restart to apply". A setting changes in one of three ways:

- The settings window sends `config.set`. `Configure::set` checks everything
  first, and one wrong value refuses the whole change. Then it restarts the
  keyboard backend if the captured keys changed, puts the values in force,
  waits until the state owner has taken them, and saves.
- A command changes a setting, for example Auri+P. The state owner uses the
  new value at once and calls `keep_setting`. The value is stored in the
  profiles in memory, and a task of its own writes the file: the state owner
  never waits for the disk.
- A profile is switched.

All three meet in `configure_profiles.rs`. A lock covers the profiles, and
what must follow at once (the pronouncer, the audio output and the speech
queue) is updated under it, so the speech queue receives changes in the order
they were made. Nothing under that lock may wait for the state owner, which
may be waiting for the lock. Slow work, such as grabbing other keys or listing
the voices of another synthesizer, is queued as `Later`.

The parts of Auri do not see `Settings`. `configure_from.rs` and
`configure_sections.rs` turn it into what each part takes: `SpeechSettings`,
the keyboard's `Setup`, and `CoreSettings` for the state owner.

Options on the command line are laid over all profiles. Once the user changes
such a setting while Auri runs, the option no longer counts.

When the keys asked for cannot be captured, the old ones stay, in force and in
the file. A settings file must not claim keys that do not work.

## Secure mode

On the login screen Auri runs in secure mode, as NVDA does. It uses a copy of
the user's settings that an administrator installed with
`auri login-screen enable`, without the remote access and agent sections,
since the first holds a session key. On GDM's login screen eSpeak NG speaks
when that copy does not choose a voice. In secure mode nothing is saved, the
control protocol refuses the methods that `login_screen.rs` lists, and the
commands in `crates/auri-core/src/secure.rs` say that they are not available.
When you add a command that shows files, starts programs or stores something,
add it there. See [security](security.md).

## Messages

What Auri says itself is in `auri-i18n`, and the words for roles and states
are in `Lexicon` in `auri-rules`. What applications provide is never
translated. A message is a variant of `Message` (or of a similar type for one
area, such as `Ui` for the windows), with its values as fields, and its English
wording stands in a `match` over the variants. The other languages are files in
`po/`, looked up by the English text. [Translating Auri](translating.md) says
how these files are written and how a text is put into the source so that they
have it.

The rules for a message are what makes more than one language possible:

- A message is a whole sentence. Never build one from translated pieces: the
  order of words differs between languages.
- Never attach a suffix to a value. In Turkish its form depends on the last
  sounds of the word, so "from Firefox" and "from Gedit" need different
  endings. Phrase the message so that the value stands alone.
- A count needs the form its language wants: Turkish has no plural after a
  number, Russian three forms and Arabic six. Use `count!`, never an `if`.
- A word that means several things in English gets a context: "May" the month,
  "off" the speech mode.
- Change case only with `auri_i18n::uppercase` and `lowercase` when the text
  is Auri's own or shown to the user. In Turkish the capital of `i` is `İ`,
  and the small letter of `I` is `ı`. Identifiers are ASCII and never pass
  through them.
- Use the words of NVDA's Turkish translation wherever NVDA has the same text,
  and Orca's where only Orca has it. Users know these words. Where you have to
  invent one, a comment says that it is Auri's own.

`Message::key` gives each message a stable name, and `Message::samples` holds
one example of each. Tests go through the samples and check that every key is
unique, that there is text, and that the Turkish text is not the English one.

`general.language` is `system` until the user chooses: the language of the
session, by `LC_ALL`, `LC_MESSAGES` or `LANG`, or English when Auri has no
words in it. `Language::of_the_session` in `spoken.rs` finds it, and
`settings::language` in `auri` is the one place that decides between the two.
The choice is independent of the language of the voice (`speech.language`) and
of the braille table, but both follow it while they are not set: the
synthesizer is asked for Auri's language, unless that is English, and the
braille table is NVDA's for it. The tests of `auri` hear English on every
system. Two things are not translated: the output of the command line, and the
reasons the control protocol gives for refusing a value.

## Adding a setting

1. Add a `spec` row to `schema_table.rs`, beside its relatives, since the file
   and `auri config default` keep this order. Choose NVDA's default where NVDA
   has the setting.
2. Add a field to `Settings`, fill it in `settings_from.rs`, and return it in
   `Settings::value`. A test fails when a default does not survive being
   written and read.
3. Decide whether a profile may hold it. If not, extend `BASE_ONLY_SECTIONS`
   or `BASE_ONLY_KEYS` in `schema.rs`.
4. Add a `words` row to `crates/auri-i18n/src/settings.rs`: the category and
   the label. Choices need rows in `CHOICES`. No test notices a missing row;
   the window then shows the key itself. Then write the files of the languages
   anew and add the Turkish to `po/tr.po`; see
   [Translating Auri](translating.md#for-those-who-change-the-program).
5. If the setting makes sense only while another has a certain value, add that
   to `requires` in `configure_remote.rs` (it serves every section). The
   window hides or disables it accordingly.
6. Hand the value to the part that uses it, in `configure_from.rs` or
   `configure_sections.rs`. For the state owner that means a field in
   `CoreSettings` (`auri-control`), one in `CoreConfig` (`auri-core`), and the
   line in `crates/auri-core/src/config.rs` that takes it over when settings
   change. Without that line the setting works only after a restart.
7. If a command changes the setting too, call `keep_setting` after changing
   the value in the core.
8. Write the settings chapter of the guide again:
   `AURI_WRITE_GUIDE=1 cargo test -p auri guide_reference`. The same test
   fails when the chapter is out of date.

## Tests

`crates/auri-config/tests` covers the files: broken ones, links, comments that
must survive, and the stack of profiles. `crates/auri/src/configure_tests.rs`
and its siblings change settings through the same calls as the windows, with a
recording speech backend, and look at what is in force and in the file.
