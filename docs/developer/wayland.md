# Wayland sessions

This page says what Auri does differently in a Wayland session, and where
each part of it is. A Wayland compositor keeps programs apart: none is told
which keys go to another program, where windows are, where the pointer is, or
what the screen shows. A screen reader needs all four, so Auri asks for each
in another way.

`crates/auri/src/session.rs` finds out the kind of session once, as Auri
starts, from the environment. It connects to nothing, because asking the X
server of a Wayland session would start it on some desktops.

## Keys

They come from the key helper. [Keyboard
input](keyboard-input.md#the-key-helper-for-wayland) describes it.

The helper gives codes of keys, not what they type. `layout_feed.rs` finds
out the layout and how a held key repeats:

- GNOME has both in its settings.
- Every other compositor hands the description of its keyboard to each
  program that asks for a keyboard. `layout_compositor.rs` does that on a
  connection of its own, without a window. It hears of a new layout there too.
  Which of several layouts is in use is told only to the window that has the
  keyboard, so Plasma's keyboard service and `swaymsg` are asked for that.
- Without such a description, Plasma's configuration file is read, and then
  the layout of the system.

## The place of a window

Programs do not know where their windows are, and say that they start at the
corner of the screen. For the window in front, Auri finds the corner
elsewhere, and adds it to what the program says. `wayland.rs` in `auri-atspi`
does that:

- GNOME Shell has the windows of the desktop among its own objects on the
  accessibility bus, one above the other. The place there is that of the
  surface, with its shadow. The shadow is as wide on the left as on the right
  and below, so the size the program tells gives the place of its window.
- KWin runs a small script that Auri gives it, which answers over the session
  bus and is taken away again (`wayland_desktop.rs` in `auri`). That is done in
  a task of its own, so a KWin that answers late keeps no script. Plasma 5 and
  Plasma 6 have the script at different paths, and both are tried.
- sway tells it through `swaymsg`.

The window in front may be another one than the window asked about: it changed
a moment ago, or the program has more than one. So its size is compared with
the size the program tells, and with another size the place counts as not
known. For KWin and sway, `corner_in` does that. A few pixels of difference
are rounding there. A shadow that only the program counts, or a title bar that
only the desktop counts, moves the corner by as much.

Elsewhere the place is not known. Nothing is then clicked, and no place is
said: a click at a wrong place can do harm. Programs written for X11 do know
their places, and what they say is taken. Qt is never believed: on Wayland it
says that a window starts at the corner of the screen it is on, which with two
screens looks like a place.

Windows behind the one in front are not looked for. The user is not in them.

GTK 4 tells the places inside its windows a little wrong: up to a dozen
pixels, because it leaves out the space around some of the boxes a control is
in. The middle of a button is still inside the button, which is what is
clicked. In a menu that is open it is wrong by up to twenty pixels.

## Moving the pointer

The key helper has a pointing device that is put at a part of the whole
desktop. `Provider::pointer` and `pointer_button` use it, so everything that
clicks on X11 clicks here too: activating by a click, the button locks, the
wheel, a word of a recognition result, and Auri Agent.
`Provider::has_pointer` says whether there is one now, since the helper can
stop and start.

## Where the pointer is

A compositor tells a program of the pointer only while it is over the
program's own window. Three desktops tell more, each to who asks in its way,
and `wayland_pointer.rs` turns what they say into the `PointerNews` that mouse
tracking lives on:

- **GNOME**, from 50 on, tells a screen reader (`gnome_pointer.rs`). It answers
  only the program with the name `org.gnome.Orca.KeyboardMonitor` on the
  session bus. Auri takes that name when nobody has it, waits for it otherwise,
  and gives it to who asks for it. After an answer GNOME says once that the
  pointer moved, and says no more until it is asked again, so a storm of moves
  costs little.
- **Plasma 6** has a script of Auri in KWin (`kwin_script.rs`). It stays there
  as long as Auri runs, tells a move no more often than X11's tracking does, and
  falls silent when its words are not taken. As the session starts, Auri may be
  there before KWin: the script is then given to it later, and again when KWin
  was started anew.
- **sway**, from 1.11 on, tells a program that records a screen where to draw
  the pointer (`sway_pointer.rs`). Auri asks for that alone and never takes a
  picture. The window there is read from the tree on sway's socket.

Plasma and sway say which window the pointer is over and where on the desktop.
A program there says of all its windows that they start at the corner, so its
top-level object is told by its title and its size.

GNOME says only where *in a window* the pointer is, and whose window that is:
its object for GTK 4, its process for others. `wayland_point.rs` in
`auri-atspi` works out the place on the desktop from the surfaces GNOME Shell
shows. A program may have more than one, and a menu is a surface of its own
whose place counts from the menu, though GNOME names the window. The pointer
goes from place to place in small steps, so the surface is the one that puts it
nearest to where it was. `Provider::pointed` gives the core the top-level
object and the place. The Java and Wine links have no such answer, so their
windows are not read there.

Nobody tells of the buttons, of the shape of the pointer, or whether a program
moved it. A move that comes soon after Auri moved the pointer is taken for
Auri's own. On a GNOME screen that is enlarged, the place in a window of X11
comes multiplied twice (Mutter 51), so nothing is read there.

## Above all windows

The Visual Highlight and the Screen Curtain change what others show. Which way
there is for that, `with_screen` in `run_parts.rs` finds out as Auri starts:

- Most compositors, KWin and sway among them, let a program put a surface on
  the overlay layer of a screen (`wlr-layer-shell`). `wayland_overlay.rs` makes
  such sheets. They take no click and no key. `wayland_highlight.rs` draws the
  frames on them: a surface for each line, so that a frame around a large window
  costs little memory.
- GNOME has no such layer. Its X server for old programs has windows that no
  window manager manages, and GNOME draws them above the others, though below
  what the shell shows itself. The highlight uses the frames of X11 there. When
  the screen is enlarged that X server counts in finer places, and the frames
  are enlarged with it.

The curtain needs more than a sheet, because the pointer and a lock screen are
above that. So the gamma ramps come first where a program may set them:

- On sway and its like, through the compositor (`wlr-gamma-control`), which
  takes them back when Auri's connection ends (`wayland_curtain.rs`). A screen
  without ramps, or whose ramps another program has, gets a black sheet.
- On GNOME, through `org.gnome.Mutter.DisplayConfig` on the session bus
  (`mutter_ramps.rs`). They stay when Auri ends, as on X11, so the guard
  process and the file of [the curtain](user-interface.md#screen-curtain) are
  used there too. GNOME answers nothing for a second or two at times, as when
  the computer wakes up. The curtain counts as lost only after ten.
- KWin offers no ramps. Every screen gets a sheet.

A sheet is black in pictures of the screen as well. KWin from 6.6 on leaves a
window out of pictures when a script asks for it, and Auri asks for its own.
Elsewhere the flag `covered` is set, and recognizing text says why it cannot be
done instead of reading a black picture.

What does nothing in the session that runs, the settings window says at those
settings; `missing` in `run_parts.rs` collects them.

## Pictures of the screen

`wayland_picture.rs` asks the desktop's portal,
`org.freedesktop.portal.Screenshot`. The first time, the desktop asks the
user. That window is still on the first picture, so when the answer took
long a second one is taken. A refusal is said, and is not the same as a
failure. On sway and Hyprland `grim` is used when it is there. Pictures are
taken one at a time, so that the desktop never asks twice at once, and each in
a task that reads and deletes its file also when nobody waits for it any more.

The portal gives the whole desktop as a file, which is deleted at once.
`wayland_screen.rs` cuts out what was asked for. A desktop drawn larger than
its own measure has more pixels than places; the widths of the two give the
factor. When the place of the window or the size of the desktop is not known,
all of the desktop is recognised for the user, and the result says that its
places are the desktop's. Auri Agent gets nothing then, because what else is on
the desktop is not for the model.

The answer of the user may take long. So the window in front is looked for
before and after the picture, and nothing is cut out when it is another or has
moved. The picture for the agent is as large as the window in the desktop's own
measure, whatever the factor is, so that a point of it is a point to click.

The portal knows a program by the unit systemd runs it in. The services of the
session, and Auri is one when it starts with the session, may ask the user at
any time. A program started from GNOME's menu may ask only while it has the
focus, which Auri never has: GNOME then refuses without a question. So a
refused Auri has systemd move it from the unit of a started program into one
beside the services of the session, and asks once more. The user is asked all
the same.

## The clipboard

A compositor gives the clipboard to the window that has the keyboard. The
programs `wl-copy` and `wl-paste` know the ways around that. `wl-copy` ends
once it has the clipboard, and only then does Auri say that something was
copied. That nothing is on the clipboard and that it cannot be read are told
apart, because a text appended to something unknown would replace it. The
state owner waits for `wl-copy` for a quarter of a second at most: a text that
was not taken by then is not said to be copied (`keyboard_backend.rs`).

## Auri's own windows

A program may not take the keyboard. [The interface](user-interface.md) says
how Auri's windows still come to the front.

## Trying it

`e2e/run.sh wayland` runs a compositor without a screen. What a real desktop
does, above all its questions, its places of windows, its pointer and its own
login screen, has to be tried in a virtual machine. The graphics card of a
virtual machine often has no gamma ramps. The kernel module `vkms` adds a card
that has them.
