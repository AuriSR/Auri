#!/usr/bin/env python3
"""A window that tells a screen reader nothing, as a game's: a GTK 3 window
whose accessibility bridge is never loaded (the scenario starts it with
NO_AT_BRIDGE=1). Titled "Space Quest"; its three buttons are only pictures of
text to a screen reader. "Start game" gives it the title "Space Quest -
playing" and shows "Level 1 started". Test fixture only.
"""
import gi
gi.require_version("Gtk", "3.0")
from gi.repository import Gtk, Pango

win = Gtk.Window(title="Space Quest")
win.set_default_size(640, 480)
box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=24, margin=40)
win.add(box)
big = Pango.FontDescription("Sans 22")
status = Gtk.Label(label="Main menu")
status.modify_font(big)
box.pack_start(status, False, False, 0)


def started(*_):
    win.set_title("Space Quest - playing")
    status.set_text("Level 1 started")


for text, does in (("Start game", started), ("Options", lambda *_: status.set_text("No options yet")), ("Quit", lambda *_: Gtk.main_quit())):
    button = Gtk.Button(label=text)
    button.get_child().modify_font(big)
    button.connect("clicked", does)
    box.pack_start(button, False, False, 0)
win.connect("destroy", Gtk.main_quit)
win.show_all()
Gtk.main()
