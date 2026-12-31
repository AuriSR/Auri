# Cursors and text

This page covers text the user edits and the ways of reading without moving
the caret: the caret and selection, typing echo, deletion, say all, line
indentation, spelling, the Auri Cursor, object navigation, the Touch Cursor,
and the mouse pointer. Reading web pages is in [browse mode](browse-mode.md);
terminals and office programs are in [applications](applications.md).

## Where the code is

`auri-text` holds pure functions over strings. All offsets are counted in
Unicode scalar values, never in bytes, because AT-SPI counts characters.

| Module | What it does |
| --- | --- |
| `units.rs` | The character, word and paragraph at an offset |
| `selection.rs` | What was selected and unselected between two selections |
| `content.rs` | `classify`: blank, masked, or text |
| `layout.rs` | Splits long text into lines and sentences |
| `indent.rs` | Indentation as words, and as tones |
| `paragraph_rule.rs` | NVDA's rule for what counts as a paragraph of text |

The state owner's side is in `auri-core/src`. `text.rs` follows the focused
text object, with `text_words.rs`, `text_edits.rs` and `text_read.rs` beside
it. `review.rs` and the `review_*.rs` files are the Auri Cursor. `touch.rs` is
the Touch Cursor, and `mouse.rs` and `mouse_act.rs` are the pointer.

## Following the focused text

When focus comes to an object with text, `read_focus_text` reads its caret,
selection and current line, and `adopt_text` stores them in a `TextTrack`. The
state owner then calls `Provider::watch_text` with that object. From then on
the event drain in `auri-atspi` forwards caret, selection and text change
events of this one object only, and it decides that without asking the
application anything. Applications report text events for objects nobody is
in, and a busy one sends thousands of them.

The caret can move between the reading and the watching, when the user presses
an arrow key as a window opens. `read_focus_text` therefore calls
`Provider::expect_text` first, and caret events of that object are forwarded
from then on. They wait in the queue until the focus was said. One for the
place that was read is not said again.

The remembered line is important. A toolkit reports a change after it made it,
and more changes may already have been made by the time Auri looks. The text
the application gives is therefore ahead of the event being handled. What a
deletion removed is cut out of the remembered line, so the line must be the
one the change was made to. For the same reason the line is not read again
while other text changes of the same object are waiting in the queue.

The fields of GNOME Shell report -1 as the place of what is typed at the end of
the text, and of a caret that goes there. `text_end.rs` counts the length of
the text along with the reports, so that each character is found where it was
put in, though the field may already hold the next ones.

Some toolkits answer an error for an offset behind the last line break, and
that is said as "blank". `NoLine` keeps this apart from an application that
does not answer in time, which must not be reported as an empty line.

## What a caret event means

An event says that the caret moved, and never why. The reason comes from the
last key. The keyboard layer reports what kind of key was pressed, and
`commands.rs` turns this into a `KeyCause`: a movement by a unit, Backspace,
Delete, typing, Enter, paste, a shortcut, and so on. `Core::cause` returns the
cause that explains an event, by the time the key was pressed. A key explains
what happens within one second, or for longer while it is held.

- After a movement key, the unit decides what is said: the character, the
  word, the line or the paragraph the caret came to.
- A movement nobody typed is silent. A chat program that moves its caret while
  a message arrives must not talk.
- An Auri command clears the last key. A key pressed before the command
  explains nothing after it.
- When the user holds an arrow key, only the last waiting caret event is
  spoken.
- A mouse click explains nothing, so clicking into text is silent unless focus
  moves too.

Some toolkits report a selection made with Shift only as caret movements.
`on_selection_changed` is therefore also called from the caret handler. The
difference from the last selection is computed by
`auri_text::selection_change`, and only the difference is spoken.

### Words

Control+Right stops in a different place depending on the toolkit. GTK,
Firefox, Chromium and WebKitGTK stop behind the word that was passed. Qt and
others stop in front of the next one. The user wants to hear the word that was
passed in the first case and the word that was reached in the second.
`word_moved_to` in `text_words.rs` decides by the `Toolkit` of the object.

What counts as one word is NVDA's rule, in `auri_text::word_unit_at`: the
Unicode word rules, with trailing white space, and with punctuation written
directly onto the word. A program may stop several times within such a word.
`TextTrack::said_word` remembers what was said, so the next stop says only the
rest.

### Texts whose arrows scroll

In a text of several lines that is only read, Qt scrolls with the arrows and
leaves the caret where it is, so no caret event comes and nothing could be said.
Qt does move the caret when the accessibility interface asks for it. While the
focus is in such a text, the group of keys `read-only` is on, and
`read_only_caret.rs` works out the place each key leads to and calls
`Provider::set_caret`. It notes the key as one that moves the caret; what is said
then comes from Qt's caret event, as in every other text. At the edge of the
text no event comes, and what the caret is on is said again. When Qt refuses the
place, the key goes to the application.

The group runs the commands of browse mode, so a key the user has changed there
is changed here too. Page Up and Page Down stay the application's.

## First letters in lists

GTK 3 has no search by first letter in list boxes and icon views, and in tree
views it opens a field that is hard to follow. `auri-atspi/src/letters.rs` marks
the items of such lists (`Snapshot::searched_by_letter`). While the focus is on
one, the group of keys `first-letter` is on, and `first_letter.rs` in
`auri-core` answers each letter: it asks for the list (`Provider::item_list`),
reads the items in growing blocks (`item_texts`), and gives the one that fits the
focus (`go_to_item`). What is said comes from the focus event that follows.
Caja reports none for a focus that was asked for, only that another icon is
selected: `go_to_item` answers `Went::Untold`, and the item is read at once.

- Not every table in a program of GTK 3 is GTK's. A cell of a sheet in
  LibreOffice takes what is typed, and a letter taken there would be lost. So
  nothing of LibreOffice is marked, and a list counts only when it names GTK as
  its toolkit (`is_made_by_gtk`), as each of GTK's own widgets does.
- Letters within a second of each other are one beginning. One letter again and
  again goes from item to item.
- The search ends after three seconds or 20,000 items.
- A letter is Auri's only while the keyboard is in the list. An editor opened
  in a cell gives no focus event in time, so the list is asked
  (`item_has_keyboard`), and otherwise the key is handed on to the application.
- A row that its filter hides looks just like one scrolled out of sight. It is
  given the focus, and when it does not come on screen, the focus goes back and
  the search goes on (`Went::Nowhere`). A list that refuses the focus altogether is
  an error: the letter goes to the application, and so do all further ones until
  the focus moves.

## Typing and deleting

The key layer does not tell the core which character was typed into an
application. A core that never receives it cannot leak a password typed into a
field that did not say it was one. The echo is taken from the text change the
application reports, and `keyboard.echo` selects characters, words, both or
none.

`on_text_inserted` must tell typing from pasting and from completion, since a
long insertion after one key press is not an echo. `TypedKeys` in
`typed_keys.rs` counts key presses whose text has not been shown yet and
compares that count with the length of the insertion. Text from an input
method for Chinese, Japanese or Korean arrives composed and is said whole. The
inserted text comes from the line just read if it covers the change, then from
a range query, and last from the event itself.

`on_text_deleted` handles removal:

- Backspace says what was removed, a character or, with Control or Alt, the
  word the program took. It is cut out of the remembered line. The text in
  the event is the second choice, because one toolkit sends spaces in place of
  the real characters.
- Delete says the character that came to the caret, and Control+Delete the
  word. With text selected it is always the character.
- The remembered selection goes with its text, for insertions as well. GTK 4
  reports no change of the selection when something is typed over it, and the
  next selection would be compared with one that is long gone.
- A shortcut that takes away all that was selected is a cut, and is said as
  "selection removed".
- Of a password only the number of removed characters is said.
- If a removed character cannot be read, nothing is said. A wrong character is
  worse than silence.

An insertion or deletion of more than 500 characters is said as a count.
`misspelt.rs` plays a sound for a misspelt word. It looks three times, up to
900 ms after the word ended, because spell checkers mark words late.

### Editors that report nothing

Online editors that draw their own document do not report what is typed.
`typed_echo.rs` covers them by asking the key layer for the characters after
all. It asks only while focus is in an editable object of a web page, in focus
mode, and the object is not protected. A character is said only when the page
has not reported it itself within 75 ms.

A page can move focus to a password field without Auri having seen it yet. The
echo therefore stops when another editable object reports a change at the time
of a key (`EventKind::TextElsewhere`), and when the window system says another
application holds the keyboard. Do not loosen these conditions without reading
[security](security.md).

## Password fields

Two rules in `text.rs` apply to everything that reads text. First, an object
known to be protected is never asked for its content. The provider gives each
object a `Protection`: `Protected` for password fields, `Possible` for entries
and terminals, which may hide what is typed. A protected line is described as
"hidden" with its length, and typing says a star for each character.

Second, a field that looks masked is hidden whatever it claims to be. If the
whole content of a single-line field is mask characters, `classify` returns
`Content::Masked`, and this is decided anew at each read. Many programs draw
their own password field and give it the role of an ordinary entry.

`Content` does not print its text in its `Debug` output. Log offsets and
lengths, never text.

## Say all

`start_say_all` reads from the caret to the end and moves the caret along.
`feed_say_all` keeps three utterances queued ahead of the one being spoken. It
runs last in the state owner's loop, so a key press is always handled first.

Speaking line by line leaves a pause at every line end, in the middle of
sentences. `Saying` in `without_pauses.rs` joins lines up to the last sentence
end it has, waits for at most ten lines, and puts an index mark at the start
of each line. When speech reports that a mark was reached, the caret is moved
to that line. When the user stops speech, the caret is therefore on the line
that was being heard. Say all ends when anything cancels speech, which it
notices by the speech queue's `cancel_epoch`. Browse mode, the Auri Cursor,
tables and recognition results use the same `Saying`.

## Line indentation

`line_indent.rs` reports indentation when `formatting.line_indentation` is set
to speech, tones or both. It is reported only where a line is read as a line,
and only when it differs from the last line reported in the same place.
`IndentState` keeps that per `Owner`: focused text, office documents, browse
mode and review are separate, because switching between them is not a change
of indentation.

The tone is played before the line. Its pitch rises by a quarter tone for each
space and by four for a tab. Indentation deeper than 72 quarter tones has no
tone and is said in words, even if only tones are chosen.

## Spelling and characters

`spelling.rs` names characters through `auri_pronounce::Pronouncer`, in the
language of the voice and not of the interface. Capitals are marked by a
higher pitch (`speech.capital_pitch_change`), by the word "cap"
(`speech.say_cap_for_capitals`), or by a beep (`speech.beep_for_capitals`).
These instructions travel inside the message as Unicode noncharacters defined
in `auri_rules::marks`, and the speech layer takes them out. Code that
compares or shortens a message must expect them.

With `speech.delayed_character_descriptions` on, the description of a letter
("Alfa") follows one second after the letter was spoken. Any key or any other
speech cancels it.

## The Auri Cursor

The Auri Cursor is NVDA's review cursor. It reads by line, word and character
without moving focus or the caret. It has three modes, in `review_modes.rs`:

- **Object** reviews the focused object, or the one the cursor was sent to.
- **Document** reviews the page that browse mode is reading.
- **Screen** reviews the open menu, else the dialog, else the window.

Object review changes to document review by itself when the browse mode
reading moves, and back when there is no browse mode (`settle_review_mode`).

### The picture

Object and screen review work on a `Model`: lines made of pieces, each piece
being text, a name, a state or a value. `review_build.rs` makes it from the
objects that are showing, after the rules of Orca's flat review. Two objects
are on one line when they overlap vertically and their middles are within five
pixels. Two lines of one object are never joined.

Rectangles are relative to the window, never to the screen, because GTK 4
cannot say where a window is on the screen. An application that cannot give
the rectangle of each line has its lines stacked in the object's rectangle.

Building is bounded to 1,500 objects and 1.5 seconds. If a limit is reached,
the picture is partial and Auri says so once. The picture is reused while the
user only reviews. It is built again when an event arrived, another key was
pressed, focus moved, the window changed size, or ten seconds passed. The
cursor then goes to the same character of the same text, wherever its line is
now, so a terminal that scrolls does not move it.

While the user reviews a terminal, its new output is held back until five
seconds after the last review command. Without this, each line of a running
build would interrupt the review.

### Commands on what is found

- `review_copy.rs` copies what was read last, or else the current line, and
  can append to the clipboard.
- `review_mark.rs` sets a start marker, and then takes the text from it to the
  cursor. In browse mode the text is selected first, and copied when the
  command is given twice. Elsewhere it can only be copied.
- `review_act.rs` clicks. It uses the object's own action if it has one, and
  otherwise asks the provider to move the pointer. Wayland lets no program do
  that, so there only the action remains.

### Object navigation

`review_navigator.rs` moves the navigator object, which is what the Auri
Cursor reviews, through the tree with the `object.*` commands. With
`review.simple_review_mode` on, layout containers are skipped as NVDA skips
them. It does not leave the window, while NVDA goes on to the desktop. Some
applications have trees that contain themselves, so each search is bounded in
steps, calls, depth and time. A search that gives up returns an error and does
not claim that there is no next object.

## The Touch Cursor

The Touch Cursor in `touch.rs` goes through the objects of a window in one
sequence. Left and Right move to the next and previous object, Up and Down to
the next object of a chosen kind, and Page Up and Page Down choose the kind.
While it is on, the key group `layers::TOUCH` is active (see [keyboard
input](keyboard-input.md#groups-of-plain-keys)). In its advanced mode the
arrow keys follow siblings, children and parents. If focus has moved, the next
step starts from the focus.

## The mouse pointer

The window system reports the pointer as `PointerNews`. Of several waiting
movements only the last is read. The provider finds the window (`window_at`),
the object (`object_at`) and the character (`offset_at_point`), and
`mouse.text_unit` decides how much text around it is said. GNOME Shell does not
name its own buttons at a point; `shell_point.rs` in `auri-atspi` finds them by
where they are.

Auri's own clicks come back as pointer events. They are recognised for one
second and not read. Chromium builds its tree again the first time it is asked
for the place of a character, so a page that reports a load within three
seconds of such a question is not treated as newly loaded.

## Tests

Most behaviour is tested in `crates/auri-core/tests/behavior/` against
`MockProvider`: the caret, typing, spelling and line indentation in `text/`,
the cursors in `review/`, editors in web pages in `web/online_editor.rs` and
`web/edited_page.rs`, and the mouse in `devices/mouse.rs`.

The mock answers at once and in order. Real toolkits do not, so a change to
the order of events needs a run against real programs. The end-to-end
scenarios write transcripts that are compared with
`e2e/golden/text_*.transcript` and `typed_fast_*.transcript`, and they fail if
a character typed into a password field was spoken. See [testing](testing.md).
