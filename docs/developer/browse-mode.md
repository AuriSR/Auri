# Browse mode

Browse mode lets the user read a web page as a document, with the arrow keys
and single letters. This page covers how the page is read from the browser,
how its lines are laid out, how the reading position is kept, and where
Chromium, Firefox and WebKitGTK differ. Browse mode in LibreOffice Writer uses
the same commands and is described in
[applications](applications.md#libreoffice). NVDA is the model throughout,
because users bring their habits from it.

## Reading without a copy of the page

NVDA runs code inside the browser and keeps a flat text copy of the whole page
there. Auri cannot: it reaches the browser through AT-SPI, where every
question is a message to the browser's main thread and back. Copying a large
page takes about a second, and the copy is wrong as soon as the page changes
without reporting it.

Auri therefore asks for the piece being read, and for nothing else. A
**piece** is a block of text, such as a paragraph, a heading, a list item or a
line of a form. The state owner holds one loaded piece and an offset in it.
Moving on means asking the provider for the next piece.

The provider offers these questions, in `auri-ax/src/provider.rs`:

| Method | Answer |
| --- | --- |
| `step` | The next or previous piece of the document |
| `piece_of` | The piece an object is in |
| `piece_text` | The text of a piece, with the objects inside it |
| `find_all` | All elements of a kind, in document order |
| `position`, `at_position` | An object as a path of child indexes, and back |

## Where the code is

In `auri-core/src`:

- `browse.rs` holds the `Browse` state and decides between browse mode and
  focus mode; `place.rs` says what kind of place an object is in; `modes.rs`
  has the commands that switch by hand.
- `doc.rs` moves the reading position; `piece.rs` loads a piece;
  `doc_speak.rs` says it; `containers.rs` says the lists, tables and landmarks
  that were entered and left; `table*.rs` move by cell.
- `nav.rs` and the `nav_*.rs` files are single letter navigation; `find.rs`,
  `modal.rs` and `windows.rs` are Find and the elements list.
- `pages.rs`, `pages_kept.rs` and `pages_restored.rs` handle pages that load.
- `activate.rs`, `pass_on.rs`, `follow.rs`, `select.rs` and `reading.rs`
  handle Enter, keys passed to the page, the browser's own caret, selection,
  and say all.

In `auri-atspi/src`:

- `document.rs`, `walk.rs` and `walk_memo.rs` find the next piece; `blocks.rs`
  and `runs.rs` decide what a piece is; `pieces.rs` and `pieces_text.rs` put
  its text together.
- `elements.rs` finds elements of a kind; `live.rs` reads live regions;
  `language.rs`, `selection.rs`, `tables.rs` and others answer what their name
  says.
- `editor*.rs` and `webkit.rs` read rich text editors as one text.
- `page*.rs` are the optional copy.

## The walk

`walk_pieces` in `walk.rs` goes from one object to the next in document order.
At each object it asks what the object is: a piece to stop at, a container to
go into, or nothing to read. The answer needs roles, children, text and
attributes, and several parts of the walk ask the same thing about the same
object. `walk_memo.rs` keeps each answer for the length of one walk. The list
of children is the most expensive question: Chromium needs about 40 ms for an
object with 2,000 children, and 0.3 ms for a small answer. The memo is thrown
away when the walk ends. Do not make it live longer: an answer remembered from
an earlier key press is the stale copy this design avoids.

A walk has a deadline of two call timeouts (`WALK_DEADLINES`). When it gives
up it returns an error, and never "no next piece", because the user would then
hear that the page has ended.

## Blocks, runs and lines

`blocks.rs` decides what begins a new line, by the rule of NVDA's `isBlock`.
Browsers report the CSS `display` value as an object attribute. Anything but
`inline`, `inline-block` and `inline-flex` is a block, whatever its role is.
The role decides only if the attribute is absent. Tables, rows and cells are
always blocks. An inline object that holds a block counts as a block too.

Take a block that holds text, then a paragraph, then more text. Chromium gives
each text an object of its own. Firefox does not: the text belongs to the
outer block, with a placeholder where the paragraph is. A walk over objects
alone would miss it. `runs.rs` therefore makes each stretch between two inner
blocks a **run** and treats it as a piece. A run has no object on the bus. Its
node id is the path of its block, a mark that no bus path can contain, and a
number, and calls about a run go to its block. Do not hand one to code that
expects a real object. A row of links or buttons with no words between them is
a run too, so that it is read as one line.

The walk and the search for the piece of an object must agree about where
blocks begin, or the reading comes to a piece the walk never stops at. Both
take their answer from the same `Standings` cache, whose entries are fresh for
one second.

### Text and lines

`pieces.rs` builds the text of a piece. The browser gives the text of an
object with the placeholder U+FFFC for each object inside. Which object that
is must be asked through the hypertext interface, and never by child index,
because Chromium counts its text objects among the children.

`auri_text::layout::lines_broken_at` splits the text into lines of at most
`browse.max_line_length` characters. The browser's own line breaks are not
used, because they depend on the width of the window.

- With `browse.screen_layout` on, links and controls stay in the line they
  stand in. Lines break by preference where such an object starts or ends.
- With it off, each link and control starts a line of its own.

One read follows at most 2,048 objects (`read_budget.rs`) and each object
once. A page can name an object inside itself, and an unbounded read would
never end.

## The reading position

The position is a loaded piece and an offset (`At` in `piece.rs`). A piece is
used again for up to ten seconds and is then read anew. Moving the reading
does not move focus. Focus goes to the reading when the user presses Tab or
Enter, switches to focus mode, or passes a key to the page.

Pages replace objects all the time, and the object being read may be gone at
the next key. `resolve` in `doc.rs` then looks for a new place: first the
object at the same path of child indexes, then the containers that were around
the reading, nearest first, then the focus, and last the top of the page.

The order of what is said depends on how the reading arrived. When it moves by
line, the role comes first ("link, Home"). When it is sent to an element, the
text comes first ("Home, link"). This is NVDA's order. Containers that were
left are said only while moving.

## Browse mode and focus mode

Each application keeps its own mode (`AppMode`). When focus moves,
`focus_placed` decides from the `Place` of the object: an edit field, a combo
box or another widget that needs the arrow keys switches to focus mode, and a
link or a button does not. The user switches by hand with Auri+Space, and
Escape leaves a focus mode that focus had switched on. The mode decides which
[key groups](keyboard-input.md#groups-of-plain-keys) are active.

Some rules in `place.rs` come from real pages:

- Frames belong to the page around them, so the outermost document counts.
- An element with the role `application` ends browse mode. A hidden frame
  inside one, where an online editor receives its keys, belongs to it.
- A dialog of a page is a document of its own, so that reading stays inside
  it.

## Single letters, the elements list and Find

`find_all` sends one query for all objects of the wanted roles
(`Collection.GetMatches`) and then looks closer at each, up to 100 at a time.
A role alone is often not enough. A form is a landmark only with a name, and a
clickable element is known by its action. For links, where nearly every answer
is right, `find_likely` skips this and only the link that is gone to is
checked.

The core gets a list of elements in document order and must find the first one
after the reading. It does so by halving, and each comparison is a climb from
one element to the document. `nav_places.rs` asks for both possible next
comparisons together with the current one, which saves waiting. The list is
kept for 800 ms, so that pressing H several times asks the page once. An
element from it is checked before use, and "no next heading" is never
concluded from it. Single letters do not wrap around at the end of the page.

`windows.rs` opens the elements list and Find as windows of `auri-ui` (see
[user interface](user-interface.md)). The window asks for its content over the
control socket, and what was chosen is carried out once focus is back in the
page. If no window can be shown, `modal.rs` offers the same two functions in
speech. Find starts one character after the reading, looks through at most
2,000 pieces, and takes at most three seconds.

## Pages that load, change and come back

A page is read from its start when it has loaded and focus is in it. Browsers
report the load before the whole page answers, so the first reading waits 100
ms. After one second a page is said to be loading. The setting
`presentation.read_pages_on_load` switches the reading off.

`pages_kept.rs` remembers the reading position for up to 256 page addresses,
in memory only. The position is asked for in the background, once the reading
has rested for a second, so that no key waits for it.

When the user goes back, Chromium may show a page it kept as it was. It then
reports only that the page has loaded, and no focus. Without
`pages_restored.rs` the reading would stay in a page that is no longer shown,
and every key would be silent. The page is accepted by its load report if it
is showing in the window the user is in and the page read before has left that
window. A page that loads in another tab does not pass this test.

Chromium also says again that a page has loaded when the user comes back to
its window. The page read last, still at the same address, is not read again
(`was_read_already`).

`follow.rs` moves the reading to the browser's caret when a link to a place in
the same page was followed or a script moved the caret. Reports from editors
without focus, which Firefox sends, are ignored.

## Live regions and language

`live.rs` reads live regions in a task of its own, because a page that adds
fifty messages must not delay a key. A browser marks every object in a region
with the attributes `container-live`, `container-atomic`, `container-relevant`
and `container-busy`. The text to say comes from the change event and not from
the page, which may have changed again. Changes that arrive within 12 ms of
each other are looked at together, so a message that is reported twice is said
once.

`language.rs` gives the language of a piece, so that a voice can be chosen. It
reads the `language` text attribute, then the object's locale. Values that are
the locale of the program and not of the content, such as `C` or
`tr_TR.UTF-8`, are dropped.

A phrase inside a piece can have a language of its own. With automatic language
switching on, `doc.rs` in the core asks for a piece with
`piece_text_with_languages`. `styles.rs` reads the run of text attributes of
each part only then, because it is a question for every run, and stops after 24
runs or 100 ms for one object: the rest is in the language of the piece. The parts whose
language is not that of the piece go through `Loaded::words` in `piece.rs` into
`Fragment::Phrases`, and speech sends the line in one announcement with a voice
for each part. The scenarios `chromium_phrases` and `firefox_phrases` check
the languages of the parts in the log.

## Editors in pages

A rich text editor keeps its text in paragraphs inside it, so its own text is
only placeholders and its caret is nowhere. `editor.rs` reads all of it as one
text, after NVDA's `MozillaCompoundTextInfo`, and translates the caret and the
changes of the paragraphs into offsets of the whole. The rest of Auri treats
it as an ordinary text field.

WebKitGTK, in which Evolution's messages are written, gives less. The body of
a page that is edited as a whole is in no list of children and not marked as
editable, and typing is not reported. `webkit.rs` finds the body through its
focus reports and compares the text after every key.

## Acting on the page

Enter is handled by `activate.rs`. It focuses the object if it takes focus and
then uses the action the object offers. If neither the object nor a link or
control around it does anything, Auri clicks the middle of its rectangle, as
NVDA does. A field to type into only gets focus, and with it focus mode.

`pass_on.rs` gives some keys to the page after all, such as Control+Enter and
the context menu key. The key layer has already taken the key, so it is asked
to send it again after focus was moved to the object.

Selected text is Auri's own selection (`select.rs`). The page does not see it
unless `browse.native_selection` is on.

## Differences between browsers

| Subject | Chromium | Firefox |
| --- | --- | --- |
| Text beside blocks | An object of its own | Part of the outer block |
| Page without a language | Gives its own language | Gives none |
| Alert dialog of a page | Role alert | Role dialog |
| Selection by a program | One over the document | One in each object |
| Address of a page | `URI` | `DocURL` |
| Choice of a closed `select` | The chosen item in its list | Since version 162 the attribute `valuetext`, without a list |

Chromium builds its web tree only when it is first asked for the attributes of
an object. The provider asks when it meets an application of the Chromium
family, or the page would stay empty. Chromium also moves its caret into a
field just before it reports the field's focus. `follow.rs` therefore waits 50
ms before it follows a caret onto something that takes focus.

## The optional copy

`page.rs` and the files beside it can hold a copy of the page's raw facts, in
the provider and below the walk, unknown to the rest of the code. It is off
unless Auri is started with `AURI_PAGE_COPY=1`. On a page of 15,000 objects
the median time from a key to its speech fell from 48 ms to about 1 ms. It is
off because Chromium does not report every change a page makes, and a wrong
line is worse than a slow one.

It works only for the Chromium family and never holds the text of a field.
When you change the copy, use `AURI_PAGE_CHECK=1`: each answer is also asked
of the browser, and differences are logged without any content.

## Tests

Core tests run against `MockProvider` and are in
`crates/auri-core/tests/behavior/web/`. The layout rules have unit tests in
`auri-atspi`: `blocks_tests.rs`, `pieces_tests.rs`, `read_bounds_tests.rs`.

A change to the walk or the layout also needs real browsers. `e2e/run.sh web`
runs the scenarios in Chromium and `e2e/run.sh firefox` those in Firefox. They
load the pages in `e2e/fixtures/pages/` and compare the speech with the
transcripts in `e2e/golden/`. Start with `chromium_browse`, `chromium_mixed`
and `chromium_links`. See [testing](testing.md).
