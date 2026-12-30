# User interface

This page covers Auri's own windows: the menu, the settings window, the
dialogs, the speech viewer and the built-in user guide. It also covers what
Auri draws on the screen itself, the visual highlight and the screen curtain,
which are not part of the window program.

## A program of its own

The windows are in `crates/auri-ui`, a GTK 4 program called `auri-ui`. The
screen reader, `auri`, has no toolkit in it. There are two reasons:

- A screen reader that shows a window is an application on the accessibility
  bus, and it has to ask that application questions. In one process, a
  question that waits for an answer blocks the thread that would give it.
- A fault in the toolkit, or a slow window, must not stop speech.

Auri reads these windows with the same rules as every other application. A
window that reads badly is therefore a fault in the window, and it is fixed
there. The rest of Auri treats the name `auri-ui` specially in a few places
only: profile triggers wait while one of these windows has the focus, and the
application dictionary and Auri Agent mean the application the user came from.

### Starting and ending

`crates/auri/src/interface.rs` starts `auri-ui --idle` when Auri starts, so
the first menu opens as fast as later ones. With `--no-interface`, it starts
when a window is first asked for. The process stays when its windows are
closed.

There is no channel from Auri to the interface. To open a window, Auri starts
`auri-ui --menu`, or another option such as `--settings` or `--elements`. GTK
passes the request to the instance that is already running, and the second
process ends. The time of the key press goes along as a start-up notification,
because a window manager puts a window in front only when the user asked for
it.

A Wayland compositor gives the keyboard to a window that comes up, but not to
an open one that asks for it: GNOME shows a notice that the window "is ready"
instead. So `front::bring` takes a window that is open behind others away and
shows it again. Use it, not `present`, wherever a window that is open already
is asked for. A window that does not have the keyboard 1.5 seconds after it
came up is reported (`interface.window-behind`), and Auri says where it is.

`auri-ui` is started with `GSK_RENDERER=cairo` and `GDK_DISABLE=gl,vulkan`,
unless the user has set these. A graphics driver would cost about a hundred
megabytes in a process that is hidden most of the time, and setting it up
keeps the first window from answering.

At exit Auri sends SIGTERM and kills the process if it is still there a second
later. The interface also asks every five seconds whether Auri is still there,
and ends if it is not.

### Talking to Auri

The interface holds no settings, commands or screen reader state. It asks for
what it shows through the [control socket](control-protocol.md) and sends what
the user changed the same way.

`link.rs` keeps the connection on a thread of its own and hands each answer to
the GTK main loop, where the function given to `Link::call` runs. Never wait
for Auri on the main loop. Auri may be asking this very window what has the
focus, and both would wait.

Methods that change settings or act for browse mode need the `configure` tier.
The control server grants it only to a process Auri started itself, recognized
by its process number and its start time, since the kernel reuses numbers.
When somebody starts `auri-ui` by hand and Auri has started none, it says
"This window can only be opened from Auri" and ends.

A window that Auri opened for browse mode, such as the elements list, closes
first and then says what was chosen. Auri acts when the focus is back in the
page. If the window asks for nothing within three seconds, or cannot be shown,
Auri speaks the list instead (`crates/auri-core/src/windows.rs`).

## The code

| Module | What it holds |
|---|---|
| `main.rs` | The options, the shared `Ctx`, the start, reporting the focus again |
| `link.rs` | The connection to Auri |
| `dialogs.rs` | Questions and messages, and helpers for Tab, Enter and Escape |
| `drop_down.rs` | The only drop-down the windows use |
| `menu.rs` | The Auri menu and its submenus |
| `settings.rs`, `settings_controls.rs` | The settings window and one control per kind of value |
| `shortcuts.rs`, `shortcuts_tree.rs`, `shortcuts_edit.rs` | Input Gestures |
| `elements.rs`, `find.rs`, `message.rs` | The windows of browse mode |
| `speech_viewer.rs`, `speech_viewer_place.rs` | The speech viewer |
| `tray.rs` | The icons in the system tray with their menus, and the open windows |
| `help.rs` | The user guide and F1 |
| `testing.rs` | What the tests share |

The other modules each hold one dialog, named after it: `symbols.rs`,
`dictionary.rs`, `profiles.rs`, `synthesizer.rs`, `remote.rs`, `addons.rs`,
`agent.rs`, `wine.rs`, `update.rs`, `exit.rs` and so on. Texts are in `auri_i18n::Ui` or in a type for
the area, never in the window code.

## Rules for widgets

The layout, the wording and the keys follow NVDA's dialogs, since many users
know them. GTK 4 differs in several places from what a screen reader user
expects. The versions named are those a fault was seen in.

### Names

Give every control a name. A control beside a label gets the `LabelledBy`
relation. A drop-down needs the relation, because it consists of several parts
and a name set on it is not used. Extra help, such as a setting's description,
goes into the accessible description.

### Drop-downs

Use `drop_down::drop_down`, never `gtk::DropDown` directly. In GTK 4.24 the
list opens with the focus on the first choice, not on the chosen one, and the
first arrow key may then do nothing. The toolkit's drop-down also ignores
Alt+Down. The helper takes care of both. For other GTK 4 applications Auri
itself makes Alt+Down work (`crates/auri-core/src/drop_down.rs`).

### Lists and trees

GTK 4 tells a screen reader nothing about the rows of its tree view. Use a
`ListBox`. If it is a tree, as in Input Gestures, give the rows the role
`TreeItem` and set the level, the position, the number of siblings and the
expanded state yourself, as `shortcuts_tree.rs` does. Keep the row widgets
when the content changes: a row that is replaced loses the focus.

### Editable combo boxes

GTK 4 has none that a screen reader can read. The Find dialog uses a text
field in which Up and Down go through earlier searches.

### Tab

In a `ListBox` Tab goes to the next row. `dialogs::tab_past_rows` makes it
leave the list. Put OK and Cancel into `dialogs::closing_row`: in GTK 4.24 Tab
passed over a row of buttons that was itself aligned to the right.

### Enter and Escape

Enter is OK everywhere except on a button and in an open drop-down list
(`dialogs::enter_is_ok`). Escape closes the window and changes nothing. A
number typed into a spin button counts only once it is entered, so the control
is updated before its value is read.

### Text that changes by itself

Auri does not read a text of a window that changes by itself. Where the user
has to hear it, call `announce` on the widget. Do this only for what Auri does
not say itself.

### Closing

The menu stays, insensitive, until the window it opened is there. If it closed
first, the application behind it would get the focus for a moment and Auri
would announce it.

### Languages written from right to left

When Auri tells the interface its language, the interface sets GTK's default
direction by it, and GTK turns the windows around. The one thing of our own is
the menu: a submenu opens with Left and closes with Right there.

### Memory

A signal handler that holds its window's state strongly keeps the closed
window alive for good. Use `dialogs::weakly` or a weak reference. Tests check
it with `testing::everything_in` and `testing::left_alive`.

### Focus that is not reported

GTK registers with the accessibility bus only after its first window exists.
What happens before that is lost. `auri-ui` therefore creates a window it
never shows, and waits half a second after its start before it shows a real
one.

Even later, GTK may report the focus of a new window before its objects can be
read, or not at all. The windows take the focus away and give it back once,
which reports it again:

- `shown` does it in a process that has only just started;
- `opened_by_a_key` and `focus_again_when_active` do it when the window
  becomes active, for windows opened by an Auri command.

Auri ignores the second report when the first one came through. A new window
that is silent when it opens usually lacks one of these calls.

## Settings and questions

The settings window is built from what `config.describe` returns. It contains
no code for a particular setting, apart from the API keys of Auri Agent and a
step size. A new setting appears by itself; see [adding a
setting](configuration-and-localization.md#adding-a-setting). OK and Apply
send only what the user changed, and a refused value keeps the window open
with a message that names the setting.

`dialogs::ask` shows a question with a default answer and the answer that
Escape gives, which must change nothing. While a question waits, the menu and
the larger dialogs do not open: Auri says so, and the question comes to the
front (`What::waits_for_answers`). Only the message that there are no tray
icons does not hold back the list of the open windows, which takes its place.

A user may leave a window before Auri has answered what was asked from it.
`tray.rs` counts what the user goes on to, and an answer to an earlier
question does nothing to the window that is open by then.

In Input Gestures the user presses a new key instead of typing its name. The
window asks Auri to capture the next one, because keys with the Auri key never
reach a window; see [keyboard input](keyboard-input.md).

## Speech viewer

The viewer shows what Auri says, one utterance per line. It waits for new text
with long requests, and has a connection of its own for them so that other
requests of the interface do not wait behind it. The text comes from the
output log, and the control server and the state owner share
`auri_control::SpeechViewer`, which holds whether the viewer is on and from
which entry it shows.

On X11 the window opens without taking the focus (`_NET_WM_USER_TIME` is 0).
It adds nothing while its text has the focus or the pointer is over it, so
that it can be read, and it is emptied when the screen is locked. Its place
and size are kept in `$XDG_STATE_HOME/auri/speech-viewer.json`, not among the
settings.

## User guide

The guide is Markdown in `docs/user-guide/en` and `docs/user-guide/tr`. In
each folder `SUMMARY.md` lists the chapters, and its order is the order of the
guide. `crates/auri-ui/build.rs` turns each language into one HTML page and
builds it into the program.

Every heading has an anchor on the line before it: `<a id="Speech"></a>`. The
build fails when a heading has no anchor, an anchor appears twice, a link
leads nowhere, `SUMMARY.md` leaves out a page, or the two languages do not
have the same anchors in the same order. `guide/markdown.rs` understands only
headings, paragraphs, lists, tables, code, bold text and links. Everything
else appears as typed.

`settings.md` and `keyboard-shortcuts.md` are written from the program's
tables: run `AURI_WRITE_GUIDE=1 cargo test -p auri guide_reference` after
changing a setting or a command. A setting's anchor is its key, so F1 in the
settings window opens the guide at the setting that has the focus.

`help.rs` writes the page into the runtime directory and opens it in the web
browser: the program for `https` addresses. It does not ask for the program
for HTML files, which on some computers is a document reader or an editor. The
place in the guide is written into the page, because an address with a `#`
part does not always survive being handed to the browser. A browser that may
not read the runtime directory (a snap) gets the address of the same guide on
GitHub, at the version that runs. If nothing can be opened, a window says so
and names the address.

## Visual highlight

The highlight draws frames around the focus, the navigator object and the
browse mode cursor. `crates/auri-core/src/highlight.rs` works out where they
go whenever one of these changes. The drawing is behind the trait
`Highlighter`; `crates/auri/src/visual_highlight.rs` implements it for X11, and
`wayland_highlight.rs` for Wayland, as [Wayland
sessions](wayland.md#above-all-windows) says.

On X11 each frame is an X window shaped to the frame itself with the Shape extension,
so it needs no compositor. Its input shape is empty, and clicks go through. An
object that moves is followed at the next change, as in NVDA.

## Screen curtain

The curtain makes the screen black by setting the gamma ramps of the X server,
or of GNOME, to zero (`crates/auri/src/screen_curtain.rs`). No window can cover
it, and the pointer and all programs work as before. But the ramps stay when
the program that set them dies, which would leave a black screen and no
speech. The original ramps are therefore kept in three places:

- in the thread that holds the curtain up, which restores them normally;
- in a guard process with its own connection, `auri curtain-guard`, which
  restores them when its pipe to Auri closes, however Auri ended;
- in a file in the runtime directory, which the next start of Auri reads.

Programs that tint the screen at night write the ramps too and would lift the
curtain without a sound. The thread checks once a second and sets them black
again. What such a program set last is what the screen gets back in the end.
Other Wayland desktops have [ways of their
own](wayland.md#above-all-windows). The warning before the curtain goes up is a window of `auri-ui`
(`curtain.rs`); the behaviour is in `crates/auri-core/src/curtain.rs`, behind
the trait `Curtain`.

Neither exists under gamescope, whose X display is not the real screen.

## Tests

`cargo test -p auri-ui` never opens a window on your desktop. Windows there
would take the focus, be read by the screen reader in use, and trigger
whatever the desktop does for a new window. `testing.rs` starts an Xvfb of its
own and switches the toolkit's connection to the accessibility bus off.
Without Xvfb the tests that need a display print a line and check nothing.

`testing::with_toolkit` runs a check on the one thread that may use GTK.
`testing::interface` gives a `Ctx` whose requests go to a channel, so a test
sees what a window asks and answers as Auri would.

How a window reads can only be tested with Auri. `e2e/run.sh interface`
opens the windows in an isolated session, presses keys, and compares what Auri
said with the transcripts in `e2e/golden` (`ui_menu`, `ui_settings` and
others). A new window needs such a
transcript. See [testing](testing.md).
