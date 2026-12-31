# Braille

This page covers how Auri uses a braille display: how it reaches the display
through BRLTTY, how text becomes cells, what the display shows and when, and
how the display's own keys and its braille keyboard are handled. Auri shows
what NVDA shows and follows NVDA's BRLTTY driver; when you are unsure how
something should behave, read NVDA's `braille.py` and `brailleInput.py`.

## Where the code is

- `auri-braille` knows displays, tables and cells, and nothing about
  applications. `brlapi.rs` is the protocol, `device.rs` the task that keeps
  the display, `translate.rs` the translation, `buffer.rs` the regions and the
  window, `keys.rs`, `key_names.rs` and `bound.rs` the display's keys, and
  `input.rs` the braille keyboard.
- `crates/auri-rules/src/braille.rs` turns a presentation into braille text,
  from the same fragments that speech is made of, with NVDA's order and short
  labels ("btn", "lnk", "h2"). Speech and braille therefore cannot disagree
  about what an object is.
- `crates/auri-core/src/braille.rs` and the modules under it decide what the
  display shows (`braille_lines.rs`, and `braille_document.rs` for a line of a
  document), look up how it is formatted (`braille_formats.rs`), run its keys
  (`braille_keys.rs`, and `braille_select.rs` for those that ask about the text
  under a cell or select it), show messages and speech
  (`braille_message.rs`), scroll by themselves (`braille_scroll.rs`), change
  the settings by command (`braille_switch.rs`), handle what is typed on it
  (`braille_input.rs`) and share it in a Remote Access session
  (`braille_remote.rs`). `containers_braille.rs` tells which containers of a
  document start and end with a line.

## Reaching the display

BRLTTY drives the hardware and offers it to programs through BrlAPI, a
protocol over a socket. Auri implements the protocol (version 8) itself in
`brlapi.rs`. The C client library blocks its caller, and calling it needs
unsafe code, which the workspace forbids.

`device::spawn` starts a task that owns the connection. The state owner sends
it `Out` messages (show a frame, use a display or not, which keys to take) and
receives `DisplayNews` (connected with a size, lost, a key). While there is no
display, the task tries again every three seconds and says nothing: most
computers have none, and one that is plugged in later is found that way.

Connecting works as BrlAPI's own client does it:

1. The address comes from `BRLAPI_HOST`; without it, the socket `0` in
   `/run/BrlAPI`, then in `/var/lib/BrlAPI`. BRLTTY uses either directory,
   depending on the distribution.
2. Auri offers the key file that `BRLAPI_AUTH` names (by default
   `/etc/brlapi.key`), and the credentials of its process when the server asks
   for them.
3. It takes the display for the terminal of its session, from `WINDOWPATH` or
   else `XDG_VTNR`, so that the display shows something else on another
   console.

`server_allowed` checks who listens on a local socket. BrlAPI's directory lets
every user create sockets, so a program of another user could wait there for
the key and the screen's content. Only a server that runs as root, as the
owner of the directory or as the user is accepted.

`AURI_BRAILLE=off` in the environment, or the setting `braille.display`,
leaves the display to BRLTTY.

## Text to cells

BRLTTY can only show text in one computer braille table, so Auri translates
the text itself and sends dots. `Translator` uses `louis-rs`, a rewrite of
liblouis in Rust, which reads liblouis's own tables. The tables are not part
of Auri: they come from `LOUIS_TABLE_PATH` or from the folders where the
distribution installs liblouis. Where a table cannot be read, a computer
braille table inside the crate is used, so a display is never blank.

A translation (`Cells`) comes with two maps, from each character to its cell
and from each cell to its character. The cursor, the selection and the routing
keys all go through them. In contracted braille, several characters share a
cell and one character may take several, so never compute one position from
the other.

With `braille.expand_at_cursor`, the word at the cursor is written in computer
braille. The cells before and after it can change when the cursor moves, which
is why a cursor movement translates the line again.

`braille.table` and `braille.input_table` name the tables. When they are not
set, `table_for_language` chooses NVDA's default for Auri's language. That is
also the table used where the chosen one cannot be read (`first_of`).

`Manner` holds what else changes the cells: `normalize` writes ligatures and
other letters in disguise as plain letters first (`braille.unicode_normalization`),
and `emphasis` marks what is bold, italic or underlined, for which the table has
signs. The maps still count the characters of the text as it was.

## Regions and the window

A `Buffer` holds a row of `Region`s and a window the size of the display over
their cells. When the focus is on a field, the regions are its containers,
each with its name and role, then the field, then the line of text at the
caret. Each region has a tag that says what a routing key on it does.

The window follows NVDA's rules:

- It does not break a word unless `braille.text_wrap` is `off` or `mark`; a row
  ends after the last space that fits. With `mark`, the last cell of a row that
  ends within a word is dots 7 and 8, and the text of that cell is the first of
  the next row.
- With `braille.text_wrap` at `syllable`, a row may also end between two
  syllables of a word that does not fit, and is marked in the same way.
  `syllables.rs` finds them with the hyphenation patterns of TeX (the crate
  `hypher`). `Region::foreign` and `Region::language` say in which language the
  words are; without one it is that of the table, or of Auri. A language
  without patterns has no syllables, and its words stay whole.
- A region with `hard_left` stays at the left edge. Moving the window back
  fills the display only as far as that region. `braille.focus_context`
  decides whether the first container that is new is such a region.
- A line of a text that is not its first line is shown alone, without the
  containers.
- The window goes to the cursor, or without one to the end of the selection
  that moves.
- A display with several rows is filled row after row, and panning moves by
  all of them.

## A line of a document

`document_line_region` puts the line together character by character. Each
character it adds is a `Shown`: the character of the piece it stands for, and
whether it is a label, which is no text of the document. The routing keys and
the cursor go by these.

The words for a link or a control are those speech uses for it: the object is
made by `object_in_line`, as `doc_speak.rs` makes it, and rendered with the
short labels. What a piece itself is (a heading, a field) comes first.

The containers around a line do not depend on where the reading came from,
unlike in speech. `containers_shown` finds which of them start and which end
with the piece: a container starts there when the piece before is outside it,
and ends there when the piece after is. Counting children would not do, since a
browser gives a list item its bullet as its first child. It asks the application
only when another piece is shown (`braille_find_fields`). The scenarios
`chromium_braille` and `firefox_braille` read a page this way.

With `braille.read_by_paragraph`, a line is a whole piece, or in a text field
the paragraph the toolkit gives.

## How text is formatted

`braille_formats.rs` finds the bold, italic, underlined, struck-through and
misspelled parts of the line shown (`Looks`), only while
`braille.formatting_display` or `braille.spelling_errors` asks for them. A text
field is asked with `text_format`, at most 32 runs of a line; a document with
the runs that the quick navigation between text of one style uses. Either has
60 ms, after which the line is shown without its formatting rather than late.
The answer is kept until the text, the focus or the formatting changes.

With `tags`, a mark is written as a label where something starts or ends, so
the cursor and the routing keys pass over it. With `liblouis`, the region
carries the ranges and the table writes its own signs. A line that starts in
bold text shows that at its start, wherever the text became bold.

## When the display changes

`braille_sync` runs after everything the state owner handles. It works out the
regions that should be shown and compares them with the ones that are. Only a
difference is translated and written. You therefore do not call braille from a
feature: change the focus, the caret or the cursor in the core, and the
display follows. Without a display the function returns at once.

What it shows depends on the tether (`braille.tether`): the focus with the
line at the caret, the line of browse mode, or the line of the Auri Cursor.
With automatic tethering, a command that moves the Auri Cursor brings the
display to it, and a movement of the focus or the caret brings it back.

Messages are the exception. The result of a command is shown over the buffer
for a few seconds, but only if the command changed nothing that the display
shows. `braille_command_starts` and `braille_command_done` compare the two
states, and `reads_at_a_cursor` lists the commands whose answer the cursor
shows already, such as reading the current line. A new command that only says
something about the cursor's place belongs in that list.

What is announced without being asked for goes to the display through
`braille_announced`, beside the line that tells add-ons of it.

With `braille.mode` set to `speech_output`, none of this applies: `say_spoken`
hands every text to `braille_spoken`, and the display shows what was said since
the last key.

Automatic scrolling and the time of a message share one timer,
`braille_deadline`. While a message is shown, scrolling waits. Whatever takes
the display elsewhere calls `braille_scroll_ends`; whatever the user does to
stay longer calls `braille_scroll_anew`.

The desktop knows nothing of a display's keys and would take the user for idle.
`braille_is_read` therefore keeps it awake while the display scrolls, and for a
minute after each key (`awake_until`, which the same timer ends).

The text of a protected field is never read for the display.

## The display's keys

BRLTTY turns the keys of every model into its own commands and sends those.
Auri asks only for the commands that are bound to something in Auri
(`keys::accepted`); BRLTTY goes on handling the others, so its own features
keep working. `keys::BUILT_IN` holds the default bindings, which are those of
NVDA's BRLTTY driver, with three more over a cell: `descchar`, `txtsel_start`
and `txtsel_set`. NVDA selects between two routing keys pressed together, which
BrlAPI cannot tell; BRLTTY's own two keys for a selection take their place.
A command with a cell comes as `Key::Route` or `Key::AtCell`, and
`braille_key_at_cell` runs it.

A display key is a gesture in the common keymap, named as NVDA names it
(`br(brltty):fwinlt`), and the user can bind it in the Input Gestures window
like any other key; see [keyboard input](keyboard-input.md#the-users-changes).
`DisplayKeys` holds the bindings. It is shared by the configuration, which
fills it, and the state owner, which reads it. While that window waits for a
key, Auri takes all of BRLTTY's commands for a moment.

The commands themselves are in `braille_keys.rs`. Panning past the end of a
line moves to the next line. A routing key puts the caret or the reading
position on the character under the cell; on the object that has the focus it
does the default action, and a press where the reading position already is
activates the element there. None of these commands speaks unless
`braille.speak_on_navigating` or `braille.speak_on_routing` says so, since the
user is reading with the fingers. Every key of the display stops speech, as a
key of the keyboard does, except panning with `braille.interrupt_speech` off.

## Typing on the braille keyboard

Displays with a braille keyboard send the dots typed. `Input` in `input.rs`
reads them back through the input table and returns `Action`s for the state
owner: type this text, press this key, say these dots.

What a cell means can depend on the next one. With an uncontracted table, a
cell is typed as soon as it makes text. With a contracted table, the whole
word is typed when the space bar ends it. Cells that make no text yet, such as
a number sign, are shown at the cursor between two marks and said by their
dots. They are not part of the application's text, which matters when a routing
key is pressed behind them; one pressed on them moves the cursor among them.

Two events drop what is waiting: the focus moves, or the caret moves for a
reason other than the typing itself. The application's reports arrive late, so
`caret_moved` ignores movements shortly after something was typed.

Whether a table is contracted is decided by NVDA's list first (`CONTRACTED`,
`NOT_CONTRACTED`) and by the table's own description only for other tables.
The descriptions of several common tables, the Turkish grade 2 table among
them, do not say it or say it wrongly.

Text goes into the application through the same typing as the keyboard's.
Where no key of the layout types a character, it is inserted into the field
through the accessibility interface. When the focus takes no text, a cell is a
key press, so the single letters of browse mode work from the braille
keyboard. The modifier commands (`braille.toggle-control` and its siblings)
hold a modifier for the next cell; Auri gives them no keys, as NVDA does not.

## In a Remote Access session

On the controlled computer, Auri writes for the smallest display that is
connected on either side. On the controlling one, the display shows the cells
that arrive, and its keys go to the other computer. See [remote
access](remote-access.md).

## Tests

`auri-braille` has unit tests for the maps, the window, the keys, the input
and the protocol, the last against a small stand-in for BRLTTY's server. If
`AURI_BRLAPI_TEST_HOST` names a running BRLTTY, the protocol is tried against
it too. The state owner's part is tested in
`crates/auri-core/tests/behavior/devices/`, where a pair of channels is the
display: `braille.rs` for the focus, `braille_pages.rs` for web pages,
`braille_moving.rs` for scrolling, speech and the settings.

End to end, `e2e/harness/brlapi_display.py` plays a display over TCP: it
records each line of cells and presses keys on request. A scenario gets it
with `BRAILLE=1`, and its transcript then has `brl` lines with the text and
the cells. All other scenarios run with `AURI_BRAILLE=off`, or they would
write on the real display of whoever runs them.
