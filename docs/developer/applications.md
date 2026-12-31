# Applications

Most applications need nothing of their own, because their toolkit reports
standard roles and events. This page covers the ones that do: terminals,
LibreOffice, formulas, text recognition, PDF viewers, desktop programs, chat,
windows without accessibility, the lock and login screens, and game
controllers. The last part explains how to add support for another one.

Programs that are not on the accessibility bus at all have pages of their own:
[Windows programs under Wine](wine.md) and [Java programs](java.md).

## Terminals

A terminal gives its text and its caret, and nothing about what the text
means. Auri starts no program in the terminal and changes no shell start-up
file. A wrapper around the shell would know more, but it would have to be set
up for each terminal, and it would sit between the user and every command.

The work is split in two:

- `auri-terminal` holds the judgement. It receives a `Frame`, the rows of the
  screen at one moment, and returns what changed and where the user is. It
  asks the system nothing, so it can be tested with recorded screens.
- `auri-core/src/terminal*.rs` makes the frames and speaks.

### What a command writes

Terminals differ in the changes they report, and some leave part of their
output out. A report is therefore only a reason to look. `terminal.rs`
compares what the terminal shows with what it showed before, and handles a
screen that scrolled in between. A terminal that reports nothing is looked at
60 ms after each key and four times a second while it has focus.

The caret of a program on another computer moves only when the answer arrives.
When the program in front only passes keys on (`ssh`, `docker`), an arrow key
is given 300 ms instead of 100 before what stands at the caret is said although
the caret did not move (`FAR_EDGE_WAIT`).

What is said depends on the last key. After Enter or Tab, new text is read.
After a typing key, as many characters as keys were pressed count as typed,
and the rest is output (`terminal_typed.rs`). Pasted text is not read back.
After Page Up and Page Down the page that came into view is read, in a pager
and in what the terminal kept.
Elsewhere a key explains what happens for one second; in a terminal it
explains everything until the next key, because a command may take minutes.

A typed password is not spoken, because nothing appears on the screen. This
works only as long as the echo comes from the screen and never from the key.

### Programs that draw the screen

Editors, file managers and dialogs move a bar or redraw a pane. To follow them
Auri must know two more things, asked through the `Host` trait:

- **The program in front.** `auri/src/terminal_front.rs` reads it from `/proc`
  and from the settings of the terminal device. A program that takes single
  keys and is not a shell draws the screen (`Front::draws`). Behind `ssh`,
  `sudo` or a container command the real program is not known. A terminal is
  known by the shell that leads its session: the number of its device is given
  to the next terminal once it is closed.
- **The colours of the cells.** `terminal_cells.rs` reads them from the screen
  in an X session, and the terminal's text attributes are the second source.
  One terminal leaves out reverse video and another is behind its own screen,
  so where the two disagree the screen is believed. In a Wayland session only
  the attributes are available. The terminals of GTK count where a stretch of
  text with one style begins and ends in bytes (`styles.rs`).
- **Whether the cursor shows.** Only the screen tells. In a Wayland session
  `Outside::shows_cursor` guesses: a cursor that stayed where it was while a
  bar moved in other rows is hidden, and one before the first letter of a lit
  row marks that row and is in no field.

Colours are asked for only while a program draws. `Tracker` then finds the
highlighted row, the button, the box to tick or the dialog, and
`terminal_tui.rs` says it in the words used for a window. A program is looked
at when it has written nothing for 30 ms, so that a screen drawn in pieces
counts as one change. A terminal may still paint the bar later than it gives
the text; the bar is then said when it shows, without the dialog again.
`presentation.terminal_programs` switches all this off.

### Lines wider than the terminal

Terminals give a line that goes over several rows as one line. When its first
rows scroll out of sight, only the rest of it is left in the text. `is_rest_of`
in `auri-terminal` recognises such a rest, or the line would be read a second
time as new output.

### Konsole

Konsole gives screen readers the first screen of all that was ever written in
it. Once it scrolled, nothing more changes there. It cuts its rows off where
they end and counts the caret in cells, and it gives places relative to itself.
`konsole.rs` in `auri-atspi` asks its program for the rows it shows, on the
session bus, and answers every question about the text from these and the caret.
This also covers the terminals in the windows of other programs of KDE, as long
as there is only one. Where the program offers nothing, or it cannot be told
which of several windows the user is in, the terminal is read as any other. A
program that does not answer there in time counts as not responding.

### Table mode, silence and progress

- **Table mode** (`terminal_table.rs`) lets the table keys move through the
  columns of a command's output. `auri_terminal::Table` finds the columns from
  the text and from the command that was typed. It tries several ways and
  takes the one that fits the rows best. If none fits, there is no table: a
  wrong header is worse than no table.
- **Silence until the prompt** (`terminal_quiet.rs`) stops reading until the
  shell waits again or something is asked. `asks.rs` recognises a question by
  its shape, because its words can be in any language.
- **Quiet regions**, in the same file, are lines that change without being
  read, such as a clock in a status line.
- **Progress** (`terminal_progress.rs`) treats a line that is written over and
  over as a progress bar. Read as text it would be scraps of numbers.

## LibreOffice

LibreOffice is recognised by its application name (`office.rs` in
`auri-atspi`), and `Snapshot::libreoffice` tells the core. The provider holds
the facts about its attributes and dangers and returns typed answers, such as
`TextFormat`, `SheetSelection` and `Comment`. The `office*.rs` files in the
core decide what to say. NVDA's behaviour is followed first, and Orca's where
NVDA has none.

Three questions must never be put to it:

- **The header cells of a cell.** In a sheet with rows to repeat, LibreOffice
  26.2 ends itself at the next edit after this question. The headers of a
  sheet are therefore set by the user, with commands of `office_sheet.rs`.
- **All children of a sheet.** A sheet says it has more than two thousand
  million, and creates each one asked for. An object with more than 5,000 is
  not asked.
- **Collection queries**, for the same reason.

Calc moves no focus between cells. The sheet reports its current cell, and
that report is followed. While Shift selects, only the selection changes, and
`office_select.rs` says what was added or removed.

A cell is edited in a line of its own, a panel called "Cell B2" with a
paragraph in it, and the input line of the window shows the same text.
`office_cell.rs` deals with what LibreOffice reports meanwhile:

- While it completes a word from the cells above, or shows a hint about a
  formula, it reports the focus of the input line dozens of times within a
  few milliseconds. The line of the cell is the first of these reports, and
  is mostly passed over before it can be read. It is remembered and read then.
- The input line is reported to have the focus also when only its content
  changed, after Control+Z or after a cell was found from the Find bar. Such a
  report counts only when what the user is on no longer says it has the focus.
- A key typed over a completion is not reported as inserted. The rest of the
  completion is taken out and put back, or only the caret moves. How many keys
  were typed and how far the caret came say what to echo.
- The box around the input line says all the time that it is defunct. The
  provider believes that of every other object (`stands_though_defunct`).

In Writer every paragraph is an object, and moving to another one moves the
focus. What is said is still decided by the key, so that Down reads a line and
Right a character. Formatting that was said last is remembered for the whole
document; otherwise each new paragraph would repeat it. After a dialog closes,
LibreOffice focuses its window's root pane, and the provider finds the
paragraph with the caret (`office_find.rs`).

Browse mode in Writer (`office_browse.rs`, `office_nav.rs`) is off until the
user switches it on for a document. It has no reading position of its own: the
caret is the position, so nothing can become stale. The document lists only
the paragraphs on the screen as its children. `office_walk.rs` goes from
paragraph to paragraph by the "flows to" and "flows from" relations, which
reach the rest. Auri follows links itself, because the link action of
LibreOffice does nothing and its key can insert a page break. An address that
is not a web page or a mail address is not opened, since a document may
contain anything.

Impress reports a new slide without moving focus. Its name and title are read
from the document.

## Formulas

Browsers on Linux do not give MathML as text. They give each element of a
formula as an object with its tag, and `mathml.rs` in `auri-atspi` writes the
MathML again from them. In a piece of a page the formula is one placeholder.

`auri-math` turns MathML into speech and braille with MathCAT, the library
NVDA uses. MathCAT keeps its state for each thread, so there are two: one
reads the formulas of a page, and one holds the formula the user moves
through. With a single thread, reading another formula would lose the user's
place. A panic in MathCAT is caught and fails that formula only, and an answer
is waited for three seconds.

The core knows only the `MathReader` trait (`math.rs`). When it gets no
answer, the letters and signs of the formula are read as they stand. MathCAT
has no Turkish rules, so formulas are spoken in English there, and `MathWords`
carries the language so that the voice can change.

## Text recognition

`recognition.rs` in the core implements NVDA's content recognition. The
navigator object's rectangle goes to a `Recognizer`; `auri/src/ocr.rs`
has that part of the screen captured, enlarges it, and gives it to the
`tesseract` program. The trait `Screen` there captures and clicks:
`ocr_x11.rs` through the X server, and `wayland_screen.rs` as [Wayland
sessions](wayland.md#pictures-of-the-screen) says. This can take many seconds, so it runs beside the state
owner. A new recognition ends an older one.

A `Recognition` says what the places of its words count from: the area that was
asked for, or all of the screen where nothing told the place of the window. A
word of the first kind is clicked through its window, one of the second kind
only on the screen.

The result is read as a small document (`recognition_result.rs`) with a key
group of its own. Each word keeps its place on the screen, so Enter can click
it. With `ocr.auto_refresh` on, it is recognised again every second and a half
and new lines are read.

## PDF documents

A viewer that reports a document role is read in browse mode without special
code. Two need help. Papers gives its page as a paragraph that takes the
focus; a quirk turns it into a text of several lines. Chromium's PDF pages are
not HTML elements, so `page_part.rs` makes landmarks of them, and links in
them never say that they can take focus, which `elements.rs` allows for.

## Desktops, mail and chat

Each of these has one file in `auri-atspi/src`:

| File | Program | What is unusual |
| --- | --- | --- |
| `shell.rs` | GNOME Shell | The Alt+Tab switcher and search keep the focus and only mark an item as selected; the window of the shell says it has the focus when it gives it back |
| `shell_point.rs` | GNOME Shell under the pointer | Asked what is at a point it names a picture inside a button, or a panel over everything, so its objects are gone through by where they are |
| `switcher.rs` | marco and metacity | The Alt+Tab popup never has the focus and renames one label |
| `chromium_menu.rs` | Chromium's own menus | An item says that it is selected, not that it has the focus |
| `konsole.rs` | Konsole | See [above](#konsole) |
| `icons.rs` | Caja, icon views of GTK | Items have the role of a picture, or of a cell in no row |
| `mail_list.rs` | Evolution | Its message list never has the focus; the canvas around it does |
| `webkit.rs` | WebKitGTK pages | See [browse mode](browse-mode.md#editors-in-pages) |
| `chat.rs` | Pidgin, Konversation | Nothing says that a conversation is live |

`chat.rs` recognises a conversation by its shape: a text of several lines that
cannot be edited, in a scroll pane, in a page tab. New messages take the same
way as live regions. The rule applies only to programs in the `PROGRAMS` list,
because the same shape elsewhere is a log. The text of a message is never
written to Auri's log.

Konversation has another shape: a page of text of Qt (`QTextBrowser`) that is
only read, in no page tab. Qt reports more than messages there. A line that is
formatted anew is taken out and put in again, and once the channel is full, old
lines go at the top while a new one is still reported at the place it had
before. `message_at` keeps how far a channel was told and takes only what
stands after that. The text is then looked for in the history, since more lines
may have gone meanwhile. Only the channel that is shown is said.

## Windows that offer nothing

Games, mpv and other programs that draw their own window are not on the
accessibility bus, so no focus event comes when the user switches to one.
`auri/src/x11_windows.rs` follows the window manager's `_NET_ACTIVE_WINDOW`
property. If no application of that process is on the bus 200 ms after the
window became active, the core receives a `PlainWindow` and says its title.
Under gamescope, which has no window manager, its own properties are used. A
Wayland compositor does not tell which window is active.

`window_text.rs` in the core puts the text of a window into a window of
Auri's, where it can be read and selected. It leaves out password fields.

## The system tray and the open windows

The command `tray.open` only opens a window of `auri-ui`, which asks for the
icons with `tray.describe` and presses one with `tray.press`. What answers is
`auri/src/tray.rs`. The state owner takes no part, so a program that hangs
behind its icon delays nothing else. Tray icons come in two kinds:

- **StatusNotifierItem.** The icon is an object on the session bus. The panel
  keeps the list of them under the name `org.kde.StatusNotifierWatcher`. Auri
  reads the list, asks each icon for its name, and calls `Activate` when it is
  pressed. The menu is a second object, with the interface
  `com.canonical.dbusmenu`, and whoever shows the tray draws it: Auri shows it
  as a menu of its own (`tray_menu.rs`), one level at a time, because programs
  fill a menu only when told that it opens. They are also told when it closes
  (`tray.menu-closed`). Icons made with libappindicator have no `Activate`, so
  the menu is shown for a left click too.
- **XEmbed.** The icon is an X11 window that the panel took into a window of
  its own. `tray_x11.rs` finds it by that: a window with `_XEMBED_INFO` whose
  parent belongs to the client that owns `_NET_SYSTEM_TRAY_S0`. Applets of the
  MATE and Xfce panels look the same and are told apart by where their program
  is installed. Such an icon can only be clicked, with XTEST. The window of the
  list closes first, and the click is sent only when the X server says that the
  pointer is on the icon, since it would otherwise go to what lies over it. For
  a double click this is asked again before the second one.

Where there is no tray of either kind, `tray_watcher.rs` takes the name of the
list and keeps it, so that programs have somewhere to register. It does so
only when the user asks for the icons: a program that finds a tray may hide its
window there instead of ending. Any panel may take the name, and Auri gives it
up when one waits for it. A program registers an icon by its path, or by a
name on the bus, which may belong to another connection than the one it calls
from.

`x11_window_list.rs` lists the windows in `_NET_CLIENT_LIST` without panels,
desktops and what asks to be left out of a taskbar, and activates one through
the window manager. When the window manager does not go there within a second,
the interface lists the windows anew. A Wayland compositor offers neither this
nor the XEmbed icons that Xwayland programs may have.

The X server is asked by one thread at a time and for four seconds at most
(`Tray::x11`). What comes later than that clicks nothing and activates
nothing.

Names and menu texts come from other programs. They are cut to one line of
limited length before they leave `tray.rs`, and never logged.

The tests bring a session bus and an X server of their own (`private_bus.rs`,
`own_display.rs`).

## Programs written for Orca

Some games and scripts speak by calling Orca's D-Bus service.
`auri/src/orca_service.rs` answers under Orca's two names, says the messages,
and accepts requests to stop speech. What controls Orca itself is refused,
`Quit` among it, because scripts use `Quit` to find out if Orca runs. Auri
gives up the names as soon as an Orca process connects to the bus, since Orca
quits when its name is taken. `AURI_ORCA_SERVICE=off` leaves the service out.

## Lock screen and login screen

While the session is locked, only the lock screen may be read. The decision is
in `session_lock_spells.rs`: a screen saver that is active counts as a lock
only with evidence, such as its unlock dialog or a lock request from logind. A
saver that only blanks the screen is not a lock.

The provider enforces it. Every call to an application that does not draw the
lock screen fails as if the application were gone (`lock.rs` in `auri-atspi`).
Do not add a check in the core instead: a check is needed for each way to read
something, and one will be forgotten. The core drops the events of such
applications and allows only the commands of `safe_while_locked`.

GNOME's lock screen is part of GNOME Shell. It is a window without a name, and
`shell.rs` names it after what it shows: the time, the date and what to press.

On the login screen Auri runs in secure mode (`secure.rs`). It saves nothing
and refuses commands that would show or change more than the screen. Two login
screens are supported, and `login_greeters.rs` does for each that is installed
what `auri login-screen` is asked for. See [security](security.md).

LightDM's GTK greeter starts the screen reader that its configuration names
(`login_screen_files.rs`). It is an X11 program, so Auri has its keys there.

### GDM's login screen

GDM's login screen is a session of GNOME Shell on Wayland, of a user that GDM
makes for it. `login_gdm.rs` writes a systemd user unit for Auri, and a
drop-in that has `gnome-session@gnome-login.target` want it. Only a login
screen starts that target. A login screen that is already shown does not
notice a change: its service manager has read its units.

The key helper does not serve the session of a login screen, so no key reaches
Auri there. Auri reads what gets the focus and has no commands. `Login` in
`login_session.rs` finds out that it is so, and `CoreConfig::keyless` tells
the core, where `login_screen.rs` holds what differs:

- A new focus stops what is being said, since no key does. It waits for an
  announcement that is less than five seconds old. GDM gives the field the
  focus again right after it said that the password was wrong.
- What is typed or deleted is told by the reports of the text alone. Each
  insertion says the word for a hidden character once.
- Auri does not say that it exits. Somebody has just signed in.

GDM keeps its login screen for some seconds after someone signed in, and for
longer when a text console is in front. `login_front.rs` follows `Active` of
Auri's own session in logind. While another session is in front, the core says
nothing, plays nothing and drops every event. When the login screen comes
back, it looks at the focus again.

Auri speaks there with its own eSpeak NG, unless the settings copied for the
login screen name a synthesizer, a module or a voice. The settings are the
only thing it reads of a user. It writes nothing outside the runtime
directory.

GNOME has a switch for Orca on the login screen. When Orca is on, Auri ends
with exit code 6, also when Orca starts later, and the unit does not start it
again. A crash or a lost connection does start it again, after one second at
first and thirty at most.

SDDM and Plasma's login manager are not supported.

## Game controllers

`auri/src/controller.rs` stops speech when a button is pressed, if
`keyboard.controller_speech_interrupt` says so. It opens controllers read-only
and never grabs them, so the game receives every event. Keyboards and mice are
never opened. A press closer than 40 ms to the last one is ignored.

## The Resource Monitor

The Resource Monitor follows the add-on for NVDA of that name
(https://github.com/kefaslungu/resourceMonitor) in its keys, its reports and
its settings. Its code is Auri's own, since the add-on asks Windows.

`resources.rs` in `auri-core` holds the state: whether its group of keys is on
and until when, and the report that was asked for. The computer is asked
through `Host::resources`, beside the state owner, and answers within eight
seconds or not at all. An answer is dropped when another key was pressed
meanwhile, since that key has silenced speech. The words are in `resources.rs`
of `auri-i18n`, which is given numbers only.

The `resources*.rs` files of the crate `auri` find the numbers out. Most stand
in files of the kernel under `/proc` and `/sys`. The tests give these functions
a folder of their own in place of `/`. What to know before you change them:

- A mounted server that is gone may block whoever asks how full it is, for
  ever. Every mount is asked on a thread of its own, and one that has not
  answered is not asked again.
- NetworkManager and iwd are only asked when they run. A D-Bus call to a name
  that nobody has can start the service, and two of them would fight over the
  wireless devices. So every question carries the flag `NO_AUTO_START`.
- `nvidia-smi` and `iw` are run with a time limit, and not in secure mode.

`resources_wifi_watch.rs` listens to both services and tells the state owner
when a connection is made or lost (`HostNews::Wifi`). It believes only signals
sent to everyone, because any user of the system bus can send one to Auri
alone. It asks its questions on a second connection: signals that wait to be
read hold back the answers on the same one.

The letters of the group are what a user types, so everything that types ends
the group: a key pressed, braille input, the Auri Agent and add-ons. Whatever
types for Auri in `auri-core` goes through `Core::types`, which sees to it. The
group also ends when the keyboard is given back or lost, or its keys would be
taken again later without a word.

## Adding support for another application

First find out what the application really reports. Run it in the test session
with `e2e/harness/probe/probe.sh`, which records every accessibility event
between key presses, and with `DUMP=1` the whole tree. Many reports of "Auri
does not read this" turn out to be a wrong role or a missing event.

Then choose the smallest place that solves it:

1. **A wrong fact**, such as a role or a useless name: add a record to
   `SNAPSHOT_QUIRKS` in `auri-ax/src/quirks.rs`. A quirk is data. It says
   which toolkit, role and application it matches, what it repairs, and in its
   `reference` the observation and version behind it.
2. **A control the application builds in its own way**: add a file to
   `auri-atspi`, as `icons.rs` does, that turns it into an ordinary snapshot.
   The core then needs no change.
3. **Information no snapshot has**: add a type and a `Provider` method in
   `auri-ax` with a default answer of "not supported", then implement it in
   `auri-atspi` and in `MockProvider`.
4. **Something new to say**: write it in the core from typed data. The core
   does not compare application names; `Snapshot::libreoffice` is the one flag
   of that kind.

Recognise things by role, state and position, never by their visible label,
which is translated. Limit the rule to the application or toolkit where the
fault was seen. Bound every walk, because a program can have a million
children. If only you or a few users need the behaviour, an
[add-on](add-ons.md) is the better place.

## Tests

Core tests with the mock are in `crates/auri-core/tests/behavior/`: the
folders `terminal/` and `office/`, and `web/math.rs`,
`devices/recognition.rs`, `focus/plain_window.rs`, `focus/toolkits.rs` and
`session/lock_screen.rs`.

`auri-terminal` replays recordings of real programs from its `tests/casts`
directory. `tests/behavior/narration.rs` compares what is said with stored
files, which `BLESS=1` writes again. `cargo run -p auri-terminal --example
show -- NAME` prints the frames of a recording. The outputs of commands that
were once read as wrong tables are in `table_corpus_tests.rs`; add yours when
you fix one.

The end-to-end scenarios run the real programs. Run the LibreOffice ones after
a LibreOffice update, because the faults described here are known only from
the running program. See [testing](testing.md).
