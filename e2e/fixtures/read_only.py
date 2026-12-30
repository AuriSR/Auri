#!/usr/bin/env python3
"""A window with fields that are only read, in the toolkit named: a line, a text of several lines, and one that is typed into. Test fixture only."""
import sys

LINE, NOTES = "AB-12", "First line of the notes.\nSecond line."
if sys.argv[1] == "qt6":
    from PySide6.QtWidgets import QApplication, QLineEdit, QPlainTextEdit, QVBoxLayout, QWidget
    app = QApplication(sys.argv)
    window = QWidget()
    window.setWindowTitle("Auri read-only fields")
    box = QVBoxLayout(window)
    town, serial, notes = QLineEdit("Ankara"), QLineEdit(LINE), QPlainTextEdit(NOTES)
    notes.setTabChangesFocus(True)
    for field, name in ((town, "Town"), (serial, "Serial number"), (notes, "Notes")):
        field.setAccessibleName(name)
        field.setReadOnly(field is not town)
        box.addWidget(field)
    window.show()
    town.setFocus()
    sys.exit(app.exec())

import gi
GTK4 = sys.argv[1] == "gtk4"
gi.require_version("Gtk", "4.0" if GTK4 else "3.0")
from gi.repository import GLib, Gtk

window = Gtk.Window(title="Auri read-only fields")
box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6)
town, serial, notes = Gtk.Entry(), Gtk.Entry(), Gtk.TextView(accepts_tab=False, vexpand=True)
town.set_text("Ankara")
serial.set_text(LINE)
notes.get_buffer().set_text(NOTES)
notes.get_buffer().place_cursor(notes.get_buffer().get_start_iter())
for field, name in ((town, "Town"), (serial, "Serial number"), (notes, "Notes")):
    if GTK4:
        field.update_property([Gtk.AccessibleProperty.LABEL], [name])
        box.append(field)
    else:
        field.get_accessible().set_name(name)
        box.add(field)
    field.set_editable(field is town)
loop = GLib.MainLoop()
if GTK4:
    window.set_child(box)
    window.connect("close-request", lambda _: loop.quit())
else:
    window.add(box)
    window.connect("destroy", lambda _: loop.quit())
    window.show_all()
window.present()
town.grab_focus()
loop.run()
