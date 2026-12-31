#!/usr/bin/env python3
"""GTK 3 fixture: a tree view with a column of check boxes, an icon view, and a list box that hides some rows. None goes
to an item by its first letters. Test fixture only."""
import gi
gi.require_version("Gtk", "3.0")
from gi.repository import GdkPixbuf, Gtk

win = Gtk.Window(title="Auri GTK3 Lists")
win.set_default_size(500, 600)
box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6)
win.add(box)


def scrolled(widget):
    window = Gtk.ScrolledWindow()
    window.set_min_content_height(120)
    window.add(widget)
    box.pack_start(window, True, True, 0)


# The rows of a tree, of which "Fruit" opens with "+".
tree = Gtk.TreeStore(bool, str)
for name, inside in (("Animals", ()), ("Fruit", ("Banana", "Blueberry")), ("Bread", ()), ("Butter", ()), ("Cheese", ())):
    row = tree.append(None, [False, name])
    for child in inside:
        tree.append(row, [False, child])
view = Gtk.TreeView(model=tree)
view.append_column(Gtk.TreeViewColumn("Buy", Gtk.CellRendererToggle(), active=0))
view.append_column(Gtk.TreeViewColumn("Food", Gtk.CellRendererText(), text=1))
view.get_accessible().set_name("Food")
scrolled(view)

icons = Gtk.ListStore(str, GdkPixbuf.Pixbuf)
picture = GdkPixbuf.Pixbuf.new(GdkPixbuf.Colorspace.RGB, False, 8, 24, 24)
for name in ("Desktop", "Documents", "Downloads", "Music"):
    icons.append([name, picture])
icon_view = Gtk.IconView(model=icons)
icon_view.set_text_column(0)
icon_view.set_pixbuf_column(1)
icon_view.get_accessible().set_name("Places")
scrolled(icon_view)

rows = Gtk.ListBox()
for number in range(60):
    for word in ("berlin", "cairo"):
        row = Gtk.ListBoxRow()
        row.word = f"{word} {number}"
        row.add(Gtk.Label(label=row.word))
        rows.add(row)
rows.set_filter_func(lambda row: row.word.startswith("cairo") or row.word == "berlin 40")
rows.get_accessible().set_name("Cities")
scrolled(rows)

win.connect("destroy", Gtk.main_quit)
win.show_all()
view.set_cursor(Gtk.TreePath(0), view.get_column(1), False)
view.grab_focus()
Gtk.main()
