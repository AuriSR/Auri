#!/usr/bin/env python3
"""GTK 3 fixture: a button that asks a question in a message dialog, and a
table with column headers. The dialog holds a password field. For what is said when a dialog opens and when
moving through the rows of a table."""
import gi
gi.require_version("Gtk", "3.0")
from gi.repository import Gtk

win = Gtk.Window(title="Auri GTK3 Dialogs")
win.connect("destroy", Gtk.main_quit)
box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6)
win.add(box)

def ask(_button):
    d = Gtk.MessageDialog(transient_for=win, modal=True, message_type=Gtk.MessageType.QUESTION,
                          buttons=Gtk.ButtonsType.NONE, text="Delete the file?")
    d.format_secondary_text("This cannot be undone.")
    d.add_button("Cancel", Gtk.ResponseType.CANCEL)
    d.add_button("Delete", Gtk.ResponseType.OK)
    d.set_title("Confirm")
    # A password in the dialog: what is said of the dialog must not hold it.
    secret = Gtk.Entry(visibility=False, text="hunter2", can_focus=False)
    d.get_message_area().add(secret)
    secret.show()
    d.run()
    d.destroy()

button = Gtk.Button(label="Delete")
button.connect("clicked", ask)
box.pack_start(button, False, False, 0)

store = Gtk.ListStore(str, str, str)
for row in (("report.odt", "12 KB", "Monday"), ("notes.txt", "1 KB", "Tuesday"), ("main.rs", "8 KB", "Friday")):
    store.append(row)
view = Gtk.TreeView(model=store)
for i, title in enumerate(("Name", "Size", "Changed")):
    view.append_column(Gtk.TreeViewColumn(title, Gtk.CellRendererText(), text=i))
view.get_accessible().set_name("Files")
box.pack_start(view, True, True, 0)

win.show_all()
button.grab_focus()
Gtk.main()
