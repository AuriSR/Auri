# Events and presentation

This page covers what happens between a report from an application and the
sentence that is spoken: how `auri-core` decides whether a report matters, and
how `auri-rules` turns an object into words. How the reports reach Auri is on
the [accessibility bus](accessibility-bus.md) page.

Applications report far more than a user wants to hear. They repeat a report,
send them out of order, and report objects that nobody is looking at. Most of
the code here decides to say nothing.

## The event queue

Every report is an `AxEvent`: a kind, the node it is about, and its arrival
time. `EventQueue` in `crates/auri-core/src/queue.rs` holds up to 1024 of them.
Pushing never waits, because the task that reads the bus must not stop. When
the queue is full, one event is dropped to make room, in this order:

1. a report that focus was lost
2. the oldest report of a change, an announcement, an alert or progress
3. the oldest report about text
4. the oldest report of focus gained
5. whatever is oldest, which is then a window or application event

The order follows what the state owner can recover from. A changed object is
read again at the next change, and an older focus is out of date once a newer
one is there. A lost "application gone" would leave Auri on an object that no
longer exists.

Dropped events are counted, and the count is in the statistics file
(`events_shed`). The end-to-end test that floods Auri with signals fails if the
count is not zero.

An event says what happened to which object. It does not say what the object
is now. `EventKind::Changed` does not even tell which property changed, since
applications send the current state as if it were new. Three kinds carry text,
because it cannot be read afterwards: announcements, short insertions, and
short removals. The last two hold it in `ChangedText`, which never prints its
contents in a log.

## Handling an event

`Core::on_event` in `dispatch.rs` passes each event to the function for its
kind. All of them are built the same way, and new ones should be:

1. Decide from what Auri already holds whether the report matters. Compare
   nodes with those in the `Tracker`; ask no application. In an event storm
   nearly everything ends here.
2. Look whether a newer event of the same kind waits in the queue
   (`any_pending`). If so, return: the last one reads the object.
3. Read the object. This is where the function waits.
4. Check again that nothing newer has come. The code calls this place the
   commit point.
5. Change the state and speak. Nothing after the commit point waits, so an
   operation that is dropped halfway has changed nothing.

`Tracker` in `core.rs` holds where the user is: the object they are on
(`focus`), the object the application named (`reported`), which is the list
when the user is on one of its items, the containers around it (`chain`), and
the snapshot that was last spoken (`presented`).

What is said about a change comes from comparing the new snapshot with
`presented`, never from the event. A repeated report then produces an empty
difference, and nothing is said.

Every decision to stay silent calls `skip` with a reason in plain words, such
as "focus event superseded by a newer one". The reason goes to the output log
and the transcript. When something is not spoken, look there first.

When an object cannot be read, Auri says nothing about it. Use `unread`
rather than a message; a user who hears "cannot read" on every other object
learns nothing from it.

## Focus

A focus event becomes speech in `focus.rs`, `focus_resolve.rs` and
`commit_focus`. Four problems shape that code.

Focus often moves faster than objects can be read. The read runs against
`focus_watch`, which changes when another object reports focus, and is dropped
when it does. A user who holds Tab hears where they stop.

One change is reported more than once. GTK 3 sends each focus event twice, and
others repeat it when the window becomes active. The same object within 150
milliseconds is skipped.

A focused object may not be ready. In a new GTK 4 window it has no role yet
when the event arrives. `resolve_focus` tries again three times, 40
milliseconds apart, then asks the window which object has the focus. A text
view of GTK 4 is read only while its document loads, and is read again too, so
that "read only" is said only of one that stays so.

A focus may go somewhere without a word of where. GTK 4 gives it to something
just made, such as the terminal in a new tab of GNOME Console, and only says
that the other object lost it. Or what had the focus is gone, and something
else was put in its place: GNOME Text Editor makes its text view anew as it
opens the documents of the last time. `focus_untold.rs` then asks the window
100 milliseconds later. The same field with the same in it was said already,
and is followed in silence.

A focus may be gone before it was read. GNOME Shell gives it to a window for a
moment on the way to another workspace. When the queue already holds that the
object lost it, nothing is said. This is for Wayland sessions only. On X11 a
program can take the keyboard for a moment, as Auri does when it waits for the
keys of a new shortcut, and toolkits report that as focus lost.

On X11, Auri's own keys take the keyboard while they are held, and toolkits
report that as leaving the window and coming back. `own_keys.rs` remembers the
last eight times this happened, because a report may be handled only after the
user pressed the next keys, and reports from those times are no news.

A key of the desktop does the same: the volume keys of MATE take the keyboard
while the settings daemon handles them. When the window that was just left is
activated again and nothing else was said in between, the focus in it is no
news and is not said again. A switcher that names a window in between makes it
news (`told_elsewhere`), so Alt+Tab back to the same window says it.

Window and focus events come in either order. After a window is activated,
Auri waits 250 milliseconds for a focus event and names the window only if
none came. When a window is left, it waits 150 milliseconds before it decides
that the user is nowhere, since the next window usually follows at once. When
none follows, `first_look.rs` asks three times within a good second which
window is active: a Wayland desktop can give the keyboard back to a window
whose toolkit does not report it.

A program that does not answer in time is said not to respond.
`late_answer.rs` then asks it again beside the state owner, for ten seconds.
When it answers and the object still has the focus, the report comes once more
through the queue. Any other report of focus or of a window ends the asking.

Lists, trees and tables often keep the focus themselves and report which item
is active or selected. `present_item` in `changes.rs` then treats the item as
the focus, and from there on reports of the container are read as reports
about its items.

## What caused it

The same event can deserve speech or silence depending on the key before it. A
caret that moves after Down reads a line; one that moves after a letter was
typed reads nothing.

The key thread reports each key with a `KeyCause`, such as `Move`, `Typing`,
`Backspace` or `Shortcut`. `Core::cause` answers which key explains a report:
the last one, if the report arrived between the press and one second after the
release. The start is moved 50 milliseconds back, because keys and signals
reach Auri on two connections and may change places on the way.

A report without a cause was made by the application. Text that comes in is
then not echoed as typing, and a value that changes by itself waits until
nothing else is being said.

## Priority and replacement

Everything spoken goes through `say` in `say.rs`, with a priority and
optionally a group.

| Priority | When it is spoken | Used for |
|---|---|---|
| `Interrupt` | now, stopping the current speech | results of commands, alerts |
| `Next` | after the current utterance | assertive announcements |
| `Normal` | in order | focus, changes, notifications |
| `Background` | when nothing else waits | values that change by themselves |

A new utterance replaces older ones of its group, also one being spoken. Focus
is one group, results of commands another, and text, changes and progress each
have their own. That is why fast navigation does not build up a backlog. A
`Background` utterance replaces only the waiting ones, so that the position of
a playing song is not cut off by itself every second.

Focus does not need `Interrupt`. A key that is pressed stops speech in the key
thread, before the state owner knows of it. Focus that moves without a key
does not cut off a message.

How the queue carries this out is described in
[speech and sound](speech-and-sound.md#the-speech-queue).

## Things away from the focus

`notices.rs` handles what appears elsewhere on the screen.

An alert is spoken at once, but only from the application the user is in. An
alert that is a window of its own gets 600 milliseconds to take the focus;
when it does, it is spoken as the dialog the user is in and not twice.

A notification is spoken from every application, without interrupting. Popups
of the desktop's notification program are ordinary windows, so `auri-atspi`
recognizes them by the program and reports `Notified`. The last 55 are kept in
memory for the commands that repeat them (`notification_history.rs`). A tool
tip is spoken the same way, but only from the application the user is in.

An announcement is text that an application asks to have spoken.
`on_announcement` takes up to 1000 characters. The same words from the same
application within half a second are said once, unless a key was pressed for
each. Programs may announce several lines and then all of them together; each
line is still said once.

Live regions of web pages arrive as announcements too. `live.rs` in
`auri-atspi` reads the region's attributes and puts together what changed, as
NVDA does, because the text may be gone by the time the state owner gets to
it. Only the page the user is reading is followed. The setting
`presentation.dynamic_content` switches live regions off and leaves other
announcements alone. More is in
[browse mode](browse-mode.md#live-regions-and-language).

Progress bars beep, speak, or both. The tone starts at 110 hertz and doubles
every 25 percent, as in NVDA. The percentage is spoken at most every ten
seconds, and always at 100.

## From an object to words

`auri-rules` has no input or output, no clock and no state. Its main function
is `present` in `engine.rs`:

    pub fn present(subject: &Snapshot, reason: Reason, ctx: &Context<'_>,
                   settings: &Settings) -> Presentation

The reason is `Focus` or `Query`. With `Query`, when the user asked what the
object is, parts that focus leaves out are included. A `Presentation` is a list
of `Fragment` values, not text: `Name("Play sound")`, `Role(CheckBox)`,
`State(Checked)`. Speech and braille are both made from this list, so they
cannot disagree about an object.

The fragments come in this order:

1. containers the user has just entered, the outermost first
2. the level in a tree, if it differs from the last one
3. the name
4. the role, and for a heading its level
5. the value
6. the states, then what a page adds, such as "current page"
7. the description
8. the shortcut key
9. the position, as in "3 of 7"
10. the error message of a field with an invalid entry

"Entered" means that the container is not in the chain of the previous focus.
Moving between two buttons of one group does not repeat the group.

Some rules that are easy to break:

- A control without a name is announced as unlabeled, never skipped. If it has
  a description, that takes the place of the name.
- A role is left out where the name is enough. For list items, tree items and
  menu items it is said only when they have no name.
- Absent states are said only where the absence matters. "Not checked" belongs
  to a check box; nobody wants "not visited".
- Nothing is said twice. A value equal to the name, a description equal to
  the value, and a container named like its content are dropped.

What a role needs is a row in `rule_for` in `table.rs`: whether its role is
said, which states in which order, whether it counts as context, and whether
position and level apply. Changing how a kind of control is announced usually
means changing one row.

`present_change` takes the snapshot before and the one after and returns only
the difference, in the same order.

## Wording

`lexicon.rs` turns fragments into a sentence. Each container is a sentence of
its own, and the parts of the object are joined with commas:

    Notifications, grouping. Play sound, check box, checked

The words for roles and states are in this file, in English; [`po/`](translating.md) has the other languages.
Toolkits offer translated role names of their own; Auri does not use them,
because the same control would then have a different name in each toolkit.
Turkish joins the name and the role as one phrase, "Kaydet düğmesi", so a
language may change the joining as well as the words. Sentences that are not
about an object are in `auri-i18n`; see
[configuration and localization](configuration-and-localization.md#messages).

The result is a `Spoken`: the text, with byte ranges for the parts in another
language and places for pauses, pitch and beeps. `render_braille` in
`braille.rs` does the same for a display, with NVDA's short labels: "btn",
"chk", "lnk".

NVDA is the reference for wording and order. Before you add or change a
phrase, look at what NVDA says in the same place, and in its Turkish catalog
for the Turkish words. Where NVDA has nothing, because the thing exists only
on Linux, Orca is the next one to look at. Users move between these programs,
and a familiar phrase needs no learning. A difference is allowed when it has a
reason, and the reason belongs in a comment.

## Tests

The rules are tested in `crates/auri-rules/tests`. A test builds a `Snapshot`,
calls `present` and compares the fragments or the sentence. It needs no
provider and no runtime, so every change of wording should have one, in both
languages if both change.

The decisions are tested in `crates/auri-core/tests`, under `focus` for most of
what is on this page. A test starts a `Core` over the `MockProvider`, sends
events and keys, and checks the output log for what was said and for what was
skipped. The clock is paused, so a test can state exactly that two events came
100 milliseconds apart.

To watch a real session, start `auri run --transcript FILE`. Every
announcement and every skip is written there with its reason.
