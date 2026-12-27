#!/usr/bin/env python3
"""A stand-in for Pidgin's conversation window, built as Pidgin builds it: a page tab for each
conversation, its history a read-only text in a scroll pane, below it the entry a message is
typed into; the notice that somebody is typing at the end of the history, on a line of its own
in a lighter font. Every F-key plays one thing that happens in the history."""
import gi
gi.require_version("Gdk", "3.0")
gi.require_version("Gtk", "3.0")
from gi.repository import Gdk, GLib, Gtk

GLib.set_prgname("Pidgin")
GLib.set_application_name("Pidgin")
window = Gtk.Window(title="Ada")
window.set_default_size(500, 400)
tabs = Gtk.Notebook()
window.add(tabs)


def conversation(name):
    box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
    history = Gtk.TextView(editable=False)
    history.get_buffer().create_tag("notice", weight=300)
    pane = Gtk.ScrolledWindow()
    pane.add(history)
    entry = Gtk.TextView()
    box.pack_start(pane, True, True, 0)
    box.pack_start(entry, False, False, 0)
    tabs.append_page(box, Gtk.Label(label=name))
    return history.get_buffer(), entry


ada, entry = conversation("Ada")
bob, _ = conversation("Bob")
# A read-only text that is no conversation: the program's log viewer.
log = Gtk.TextView(editable=False)
log_window = Gtk.ScrolledWindow()
log_window.add(log)
box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
window.remove(tabs)
box.pack_start(tabs, True, True, 0)
box.pack_start(log_window, True, True, 0)
window.add(box)
notice = {}


def unnotice(buffer):
    if buffer in notice:
        start = buffer.get_iter_at_offset(notice.pop(buffer))
        buffer.delete(start, buffer.get_end_iter())


def message(buffer, text):
    unnotice(buffer)
    buffer.insert(buffer.get_end_iter(), "\n" + text)


def typing(buffer, text):
    unnotice(buffer)
    notice[buffer] = buffer.get_char_count()
    buffer.insert_with_tags_by_name(buffer.get_end_iter(), "\n" + text, "notice")


PLAYS = {
    Gdk.KEY_F2: lambda: message(ada, "(10:01) Ada: Hello there"),
    Gdk.KEY_F3: lambda: typing(ada, "Ada is typing..."),
    Gdk.KEY_F4: lambda: typing(ada, " "),
    Gdk.KEY_F5: lambda: message(bob, "(10:02) Bob: In the other tab"),
    Gdk.KEY_F6: lambda: log.get_buffer().insert_at_cursor("\nA line of the log"),
}


def pressed(_window, event):
    play = PLAYS.get(event.keyval)
    if play:
        GLib.timeout_add(200, lambda: play() and False)
    return bool(play)


window.connect("key-press-event", pressed)
window.connect("destroy", Gtk.main_quit)
window.show_all()
entry.grab_focus()
Gtk.main()
