# Accessibility bus

This page covers how Auri learns what is on the screen: the object model in
`auri-ax`, its implementation over the accessibility bus in `auri-atspi`, the
corrections for toolkits and programs that report something wrong, and the
stand-in used in tests.

On Linux, applications describe their windows over AT-SPI, a set of D-Bus
interfaces on a bus of its own. Every object of every window has a path on the
connection of its application, and is asked with method calls. Each call goes
to another process, which answers on its main thread, when it has time.

## Two crates

`auri-ax` is the model: node identities, snapshots, roles, states, events and
the trait `Provider`. It knows no D-Bus and does no input or output. The rest
of Auri depends on it.

`auri-atspi` is one implementation of the model. All D-Bus names, interface
strings and role numbers stay inside it, most of them in `wire.rs`. Its
modules:

| Module | Contents |
|---|---|
| `platform.rs` | connection, registration, reconnecting |
| `drain.rs`, `drain_window.rs`, `drain_budget.rs` | signals turned into events |
| `calls.rs` | method calls with a deadline |
| `provider.rs`, `trait_impl.rs` | snapshots, and the `Provider` trait |
| `document.rs` and the modules under it | pages: pieces, walking, finding elements, tables |
| `names.rs`, `details.rs` | names from labels and content, position, row |
| `live.rs` | live regions |
| `editor.rs`, `office.rs`, `shell.rs`, `shell_actions.rs`, `shell_point.rs`, `webkit.rs`, `chat.rs`, `icons.rs`, `letters.rs`, `mail_list.rs` | what one kind of program needs |
| `lock.rs` | what may not be read while the screen is locked |

It calls the bus through `zbus` directly. The Rust crates that wrap AT-SPI
exist, but their connection layer has no deadline for a call, and Auri needs
its own handling around every call anyway.

## Nodes

A `NodeId` is the bus name of the application, the path of the object, and a
generation. Toolkits reuse paths: the object that has a path now may be another
one than a second ago. When an object is reported defunct, `retire` raises the
generation for its path, and every call with the old `NodeId` returns
`AxError::Gone`.

Do not identify an object by its name, role or place. Two "OK" buttons are the
rule, not the exception.

A few node identifiers name no object of the bus. A path with a `#` in it is a
run: a stretch of a block's own text between the blocks inside it, which
Firefox gives no object for (`runs.rs`). Nodes of Windows and Java programs
have application names that start with `wine:` and `java:`.

## Snapshots

`Provider::snapshot` returns a `Snapshot`: role, name, description, states,
value, level, position and so on, read together at one moment. It is a plain
value. Rules work on snapshots and never go back to the application.

`AtspiProvider::read` in `provider.rs` builds it. It asks the basic properties
in one round trip, then only what the role calls for, such as the value of a
slider. After that it repairs what it got: a missing name is taken from the
label, or for some roles from the content; the quirks below are applied last.

A text field that cannot be changed is still a field: `Role::Entry` with the
state `ReadOnly`, which is said as "edit, read only". The bus has no role for
it, and toolkits only take the state "editable" away, which leaves a text like
any other. `Role::with_states` makes it a field again when it takes the focus
and says it is read only. GTK 3 does not say even that; a quirk adds it. Two
toolkits are put right by `quirks::states_repaired`, wherever states are read:
Chromium says that what is read only cannot be used either, and Firefox says of
a field only how many lines it has. A page of text of Qt (`QTextBrowser`) calls
itself a label; a quirk makes a field of it where it has several lines and takes
the focus. Firefox tells nothing at all of a check box
that is read only.

Three rules hold for snapshots:

- A snapshot never contains the text of a text field. Text comes from the text
  functions of the trait, for an object the caller names.
- `Snapshot::protection` says whether the object may hold a password.
  `Protected` is a password field; `Possible` is every editable object and
  terminal, because toolkits do not mark password fields reliably. The state
  owner decides from it what it may ask for and say.
- Nothing in a snapshot is trusted later. Auri keeps no mirror of the
  applications' trees, because toolkits do not report every change, and a
  wrong word costs more than a round trip. Some answers are kept for the
  length of one walk through a page; see
  [performance](performance.md#asking-less).

## The Provider trait

`auri_ax::Provider` is everything the state owner can ask or have done:
snapshots, ancestors, text, pages, tables, the pointer, actions. Four errors
are possible:

- `Gone`: the object or its application no longer exists.
- `Unresponsive`: the application missed a deadline.
- `NotSupported`: the object does not offer what was asked.
- `Application`: the application answered with an error or with nonsense.

Callers treat them differently, so keep them apart in a new implementation.
`Unresponsive` in particular must be passed on. Treating it as "nothing there"
makes the next step ask the same hung application again.

Every operation is bounded in time and in the number of objects it looks at.
Applications can return trees with loops, texts of millions of characters and
lists of a hundred thousand children, and some do by mistake. The limits are
constants at the top of each module (`MAX_ANCESTORS`, `MAX_READ_OBJECTS`,
`MAX_LISTED_CHILDREN`). Give a new loop over what an application says a limit
of the same kind.

The `watch_…` functions (`watch_text`, `watch_changes`, `watch_window`,
`watch_document`, `watch_toggles`) tell the provider which object the state
owner is interested in. Most reports about other objects are dropped before
they reach the queue.

New functions of the trait get a default that means "not supported" where that
is an honest answer, so that the Wine link, the Java link and the test
provider need no change.

## Deadlines and hung applications

Every question to an application goes through `Caller` in `calls.rs`. The
deadline of `Caller::call` is 800 milliseconds (`auri run --call-timeout-ms`).
An application that misses it is marked, and for the next second every call to
it fails at once instead of waiting again. The mark is also lifted by a signal
from the application, if it comes at least 50 milliseconds after the miss; an
earlier one may have been sent before the application stopped.

One announcement needs several dozen calls. With the mark a hung application
costs one deadline, without it each call would cost one.

`Caller::probe` is for questions to a program that may still be starting. It
has a shorter deadline, and missing it marks nothing. Use it for work in the
background that no user is waiting for. It is also right for a question to
every program at once, of which only one is meant: `focused_stage` looks for
GNOME Shell that way.

Konsole is asked on the session bus too (`konsole.rs`), which `Caller` knows
nothing of. A deadline missed there is told with `Caller::missed`, which marks
the program like any other. Do the same for another program that is asked past
`Caller`.

While the screen is locked, `Caller` answers `Gone` for every application that
does not draw the lock screen. It is done here, below everything else, so that
no feature can forget it.

Independent questions are asked together with `tokio::join!` or `join_all`.
Asked one after the other, the round trips add up.

## The drain

A D-Bus connection that is not read stalls: replies wait behind signals, so
every call on it times out. One task, `drain`, therefore does nothing but read
the connection, turn signals into `AxEvent` values and hand them to a function
that puts them in the state owner's queue.

It never asks an application anything and never waits. Where an event cannot
be judged without a question, such as whether an object that appeared is an
alert, the question goes to a task of its own, and at most 20 of each kind are
asked each second. What comes beyond that is dropped, as an alert is, or passed
on unasked where that would lose too much: the focus of GNOME Shell's window,
and a notification of the desktop. Live regions, web editors and GNOME Shell have followers beside the
drain, which get their signals through bounded channels.

The arrival time is taken here. AT-SPI signals carry no time of their own, and
everything that matches a report to a key uses this one.

If you need a new kind of signal, it has to be named twice in `platform.rs`:
in `registered_events`, which makes applications send it, and among the match
rules in `attach`, which makes the bus pass it on. Match rules should be as
narrow as D-Bus allows. `StateChanged` is matched by the name of the state,
because some applications send thousands of others.

## Getting applications to talk

Most toolkits stay silent until something asks for accessibility. The switch
is the property `IsEnabled` of `org.a11y.Status` on the session bus, and how
Auri sets it matters:

- Registering listeners with the registry is enough on current versions of
  at-spi2-core, which derive the property from the listeners and clear it when
  the last one leaves, also after a crash.
- On older versions Auri waits one second for that and then sets the property
  itself. It never sets it back to false, since another program may rely on
  it.
- Auri never touches the separate setting that says a screen reader is
  enabled. On older desktops writing it starts Orca. `e2e/run.sh` fails when
  its name appears in the source.

What the toolkits do with it:

- GTK 4 sends no events until a listener is registered. Qt watches the
  property and starts when it changes.
- Firefox started before Auri becomes accessible the next time its window is
  activated.
- Chromium, and every program built on it, reads the property once, when it
  opens its first window. Started before Auri, it stays silent until it is
  restarted. `doctor.rs` in the crate `auri` compares the windows of the X
  server with the applications on the bus, and Auri tells the user which
  program to start again. In a Wayland session it finds these programs by their
  processes. A program of another session of the same user is left out: it is on
  another bus. Chromium wipes its environment, so the nearest process above it
  that names the directory of its session tells which one that is.
- Chromium also builds the tree of a page only when asked. The first
  `GetAttributes` on its root object does that, so `learn_application` sends
  one to every Chromium program it meets.

A program that has just connected may not answer yet. Auri therefore probes a
new connection up to three times within its first six seconds.

## Corrections for toolkits and programs

Every toolkit reports something wrong. There are two places for correcting it.

`crates/auri-ax/src/quirks.rs` is a table, `SNAPSHOT_QUIRKS`. Each record says
which toolkit, role and application it is for, what to repair, and which
observation it is based on. `apply` runs over every snapshot, and the ids of
the records that matched are kept in `Snapshot::quirks`. An example: a Qt
window reports the role "filler"; the record `qt-toplevel-filler-is-window`
makes it a window. Use this table when one snapshot holds enough to see and to
repair the fault.

Everything that needs a question, a memory or a series of events is a module
of `auri-atspi`. Some of what they deal with:

- GNOME opens its overview after signing in and tells nothing of it: the shell's
  window has the focus without being active. `first_look.rs` in the core looks
  for what is active a few times more after Auri starts, and `shell.rs` answers
  with the overview. When the overview hides over an empty desktop, the shell
  gives the focus back to something hidden in it; the window itself is reported
  then, so that the overview is said when it opens again.
- GNOME Shell draws the whole desktop in one window called "Main stage". The
  item chosen in its window switcher never gets the focus and only says that
  it is selected (`shell.rs`). The window itself says it has the focus each
  time a menu closes, just after the program that really has it; it is asked
  30 ms later whether it still does.
- The buttons of a notification in GNOME's list are hidden, no key reaches them,
  and they have no action to carry out over the bus. A hidden button takes the
  focus all the same, and Enter then presses it (`shell_actions.rs`; the list
  the user chooses from is `notification_actions.rs` in the core).
- The window switcher of MATE renames a label with every Tab and reports
  nothing else (`switcher.rs`). Chromium's own menus mark an item as selected
  (`chromium_menu.rs`).
- A notification of MATE is reported before its words are in it.
  `drain_window.rs` waits until they stay the same.
- The questions of libadwaita keep their words deep inside, and the dialog
  names them as what describes it (`dialog_text`).
- Rich text editors in pages keep their text in paragraphs, which alone report
  the caret. `editor.rs` puts them together as one field.
- WebKitGTK names the body of an edited page only in focus reports and reports
  nothing that is typed. `webkit.rs` compares the text after each key.
- Evolution's message list never says it has the focus and names only a cell
  (`mail_list.rs`).
- Icons in Caja have the role of a picture and must be read as list items
  (`icons.rs`).
- GTK 3 gives lists and trees as tables, whose cells have no place among
  others. `place_of_row` in `details.rs` takes the row for it. The table of a
  tree goes on through every open branch, so there the rows that name the same
  parent are counted, in tables of up to 128 rows and for up to 60 ms.
- A menu holds the items it hides. Only the visible ones are counted
  (`place_among_siblings`), in menus of up to 128 items.
- A program that hid its window in the system tray can go on saying that the
  window is active. On X11 `active_window` passes over a window whose process is
  not the one in front, which `x11_windows.rs` in `auri` knows from the X server.
- Mutter's program that draws the frames of X windows comes to the front
  together with every such window, and is ignored.

Some checks for a toolkit or for LibreOffice are in `auri-core`, where the
order of events matters rather than the data. Put a new one there only when
the provider cannot hide the difference, and name the program and what it does
in a comment. How Auri treats particular programs is described in
[applications](applications.md).

## Losing the bus

The bus can close Auri's connection. It does so when the messages it holds for
the user's programs exceed a limit that all of them share, which one program
that stopped reading can cause. The drain ends, and `supervise` takes over: it
sends `Disconnected`, waits half a second, asks the launcher for the address
(a restarted bus has a new one) and tries again, doubling the wait up to ten
seconds. Then everything is registered anew, `Reconnected` is sent, and the
state owner looks for the active window.

No node from before is valid afterwards, and `connection_replaced` clears every
table that holds one. A new cache in the provider has to be cleared there too.

Afterwards Auri writes the processes connected to the bus into
`accessibility-bus-lost.txt` in its state directory. The program that caused
the loss is often still among them.

## The test provider

`auri-testkit` has `MockProvider`, a `Provider` over a tree in memory. Nearly
all tests of `auri-core` use it. A test adds objects with
`add(node(3), Some(&window), Role::Button, "Save", &[State::Focused])`, pushes
events into the queue, and compares what was said.

It can also misbehave the way applications do: `set_delay` makes an object
slow, `set_unreadable` makes the first reads fail, `set_gone` removes an
object, `set_unresponsive` hangs the application, `set_withheld` puts it below
a lock screen. Tests run in paused tokio time, so a delay of a second takes
none. It counts too: `snapshot_calls`, `text_reads` and `searches_asked` let a
test fail when a change makes a feature ask more than before.

The provider for the bus has unit tests beside its code. Those that need a bus
start a `dbus-daemon` of their own (`read_bounds_tests.rs`) and never use the
user's. Real toolkits are covered by the [end-to-end tests](testing.md).

To see what an application is asked, run Auri with `--log-level trace`. Every
call is logged with its path, its method and the time it took, and without
the answer.
