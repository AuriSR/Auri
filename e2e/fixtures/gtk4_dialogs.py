#!/usr/bin/env python3
"""GTK 4 fixture: a button that asks a question in a dialog, and a column
view with headers."""
import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, Gio, GObject

class Row(GObject.Object):
    def __init__(self, name, size, changed):
        super().__init__()
        self.name, self.size, self.changed = name, size, changed

def activate(app):
    win = Gtk.ApplicationWindow(application=app, title="Auri GTK4 Dialogs")
    box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6)
    win.set_child(box)

    def ask(_button):
        d = Gtk.MessageDialog(transient_for=win, modal=True, message_type=Gtk.MessageType.QUESTION,
                              buttons=Gtk.ButtonsType.NONE, text="Delete the file?",
                              secondary_text="This cannot be undone.")
        d.set_title("Confirm")
        d.add_button("Cancel", Gtk.ResponseType.CANCEL)
        d.add_button("Delete", Gtk.ResponseType.OK)
        d.connect("response", lambda dialog, _r: dialog.destroy())
        d.present()

    button = Gtk.Button(label="Delete")
    button.connect("clicked", ask)
    box.append(button)

    store = Gio.ListStore(item_type=Row)
    for row in (("report.odt", "12 KB", "Monday"), ("notes.txt", "1 KB", "Tuesday"), ("main.rs", "8 KB", "Friday")):
        store.append(Row(*row))
    view = Gtk.ColumnView(model=Gtk.SingleSelection(model=store))
    for title, field in (("Name", "name"), ("Size", "size"), ("Changed", "changed")):
        factory = Gtk.SignalListItemFactory()
        factory.connect("setup", lambda _f, item: item.set_child(Gtk.Label(xalign=0)))
        factory.connect("bind", lambda _f, item, field=field: item.get_child().set_label(getattr(item.get_item(), field)))
        view.append_column(Gtk.ColumnViewColumn(title=title, factory=factory))
    box.append(view)
    win.present()
    button.grab_focus()

app = Gtk.Application(application_id="org.auri.fixture.gtk4dialogs")
app.connect("activate", activate)
app.run([])
