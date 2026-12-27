#!/usr/bin/env python3
"""A WebKitGTK page the program made editable as a whole, as Evolution's message composer is: a
subject field and, below it, the body, of which the page itself says nothing. A second window, "Notes",
is behind it. Test fixture only.

usage: webkit_editor.py [HTML of the body [read]]   read: the page is only read, as a message received is"""
import sys
import gi
gi.require_version("Gtk", "3.0")
gi.require_version("WebKit2", "4.1")
from gi.repository import Gtk, WebKit2

win = Gtk.Window(title="Compose Message")
win.set_default_size(700, 500)
box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
win.add(box)
row = Gtk.Box(spacing=6)
label = Gtk.Label.new_with_mnemonic("S_ubject:")
subject = Gtk.Entry()
label.set_mnemonic_widget(subject)
row.pack_start(label, False, False, 0)
row.pack_start(subject, True, True, 0)
box.pack_start(row, False, False, 0)
view = WebKit2.WebView()
view.set_editable(sys.argv[2:] != ["read"])
view.load_html("<!doctype html><html><body>%s</body></html>" % (sys.argv[1] if len(sys.argv) > 1 else "<div><br></div>"), None)
box.pack_start(view, True, True, 0)
win.connect("destroy", Gtk.main_quit)
notes = Gtk.Window(title="Notes")
notes.add(Gtk.Entry())
notes.show_all()
win.show_all()
subject.grab_focus()
win.present()
Gtk.main()
