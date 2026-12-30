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
their places, and what they say is taken.

Windows behind the one in front are not looked for. The user is not in them.

GTK 4 tells the places inside its windows a little wrong: up to a dozen
pixels, because it leaves out the space around some of the boxes a control is
in. The middle of a button is still inside the button, which is what is
clicked.

## The pointer

The key helper has a pointing device that is put at a part of the whole
desktop. `Provider::pointer` and `pointer_button` use it, so everything that
clicks on X11 clicks here too: activating by a click, the button locks, the
wheel, a word of a recognition result, and Auri Agent.
`Provider::has_pointer` says whether there is one now, since the helper can
stop and start. No program is told where the real pointer is, so there is no
mouse tracking.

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

## What there is not

The screen curtain and the visual highlight need to change what others show,
which no compositor offers to programs. Their groups in the settings say that
they do nothing here.

## Trying it

`e2e/run.sh wayland` runs a compositor without a screen. What a real desktop
does, above all its questions, its places of windows and its own login
screen, has to be tried in a virtual machine.
