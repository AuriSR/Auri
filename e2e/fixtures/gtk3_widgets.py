#!/usr/bin/env python3
"""GTK 3 fixture: controls whose state, value, or selection changes while they have focus. Test fixture only."""
import gi
gi.require_version("Gtk", "3.0")
from gi.repository import Gtk

win = Gtk.Window(title="Auri GTK3 Widgets")
win.set_default_size(700, 700)
outer = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
win.add(outer)

bar = Gtk.MenuBar()
file_menu = Gtk.Menu()
file_item = Gtk.MenuItem.new_with_mnemonic("_File"); file_item.set_submenu(file_menu)
for label in ("New", "Open…"):
    file_menu.append(Gtk.MenuItem(label=label))
wrap = Gtk.CheckMenuItem(label="Word wrap"); file_menu.append(wrap)
recent = Gtk.MenuItem(label="Recent"); recent_menu = Gtk.Menu(); recent.set_submenu(recent_menu)
recent_menu.append(Gtk.MenuItem(label="one.txt")); recent_menu.append(Gtk.MenuItem(label="two.txt"))
file_menu.append(recent)
disabled = Gtk.MenuItem(label="Print"); disabled.set_sensitive(False); file_menu.append(disabled)
quit_item = Gtk.MenuItem(label="Quit"); file_menu.append(quit_item)
edit_menu = Gtk.Menu()
edit_item = Gtk.MenuItem.new_with_mnemonic("_Edit"); edit_item.set_submenu(edit_menu)
edit_menu.append(Gtk.MenuItem(label="Copy")); edit_menu.append(Gtk.MenuItem(label="Paste"))
bar.append(file_item); bar.append(edit_item)
outer.pack_start(bar, False, False, 0)

box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6, margin=12)
outer.pack_start(box, True, True, 0)

check = Gtk.CheckButton(label="Play sound"); box.pack_start(check, False, False, 0)
toggle = Gtk.ToggleButton(label="Bold"); box.pack_start(toggle, False, False, 0)

row = Gtk.Box(spacing=6)
switch_label = Gtk.Label.new_with_mnemonic("_Wi-Fi"); switch = Gtk.Switch()
switch_label.set_mnemonic_widget(switch)
row.pack_start(switch_label, False, False, 0); row.pack_start(switch, False, False, 0)
box.pack_start(row, False, False, 0)

billing = Gtk.Frame(label="Billing"); bb = Gtk.Box(spacing=6, margin=6); billing.add(bb)
monthly = Gtk.RadioButton.new_with_label_from_widget(None, "Monthly")
yearly = Gtk.RadioButton.new_with_label_from_widget(monthly, "Yearly")
bb.pack_start(monthly, False, False, 0); bb.pack_start(yearly, False, False, 0)
box.pack_start(billing, False, False, 0)

row = Gtk.Box(spacing=6)
volume_label = Gtk.Label.new_with_mnemonic("_Volume")
volume = Gtk.Scale.new_with_range(Gtk.Orientation.HORIZONTAL, 0, 100, 10); volume.set_value(40)
volume_label.set_mnemonic_widget(volume)
row.pack_start(volume_label, False, False, 0); row.pack_start(volume, True, True, 0)
box.pack_start(row, False, False, 0)

row = Gtk.Box(spacing=6)
copies_label = Gtk.Label.new_with_mnemonic("_Copies")
copies = Gtk.SpinButton.new_with_range(1, 10, 1); copies.set_value(2)
copies_label.set_mnemonic_widget(copies)
row.pack_start(copies_label, False, False, 0); row.pack_start(copies, False, False, 0)
box.pack_start(row, False, False, 0)

row = Gtk.Box(spacing=6)
language_label = Gtk.Label.new_with_mnemonic("_Language")
language = Gtk.ComboBoxText()
for name in ("English", "Turkish", "German"):
    language.append_text(name)
language.set_active(0)
language_label.set_mnemonic_widget(language)
row.pack_start(language_label, False, False, 0); row.pack_start(language, False, False, 0)
box.pack_start(row, False, False, 0)

expander = Gtk.Expander(label="Advanced")
expander.add(Gtk.CheckButton(label="Verbose"))
box.pack_start(expander, False, False, 0)

notebook = Gtk.Notebook()
for title in ("General", "Privacy", "About"):
    notebook.append_page(Gtk.Label(label=title + " page"), Gtk.Label(label=title))
box.pack_start(notebook, False, False, 0)

store = Gtk.TreeStore(str, str)
store.append(None, ["report.odt", "12 KB"])
store.append(None, ["notes.txt", "1 KB"])
src = store.append(None, ["src", "folder"])
store.append(src, ["main.rs", "4 KB"])
tree = Gtk.TreeView(model=store); tree.get_accessible().set_name("Files")
for i, title in enumerate(("Name", "Size")):
    tree.append_column(Gtk.TreeViewColumn(title, Gtk.CellRendererText(), text=i))
box.pack_start(tree, True, True, 0)

row = Gtk.Box(spacing=6)
apply_button = Gtk.Button(label="Apply"); reset = Gtk.Button(label="Reset")
row.pack_start(apply_button, False, False, 0); row.pack_start(reset, False, False, 0)
box.pack_start(row, False, False, 0)


def applied(*_):
    apply_button.set_label("Applied")
    reset.set_sensitive(False)


apply_button.connect("clicked", applied)
quit_item.connect("activate", Gtk.main_quit)
win.connect("destroy", Gtk.main_quit)
win.show_all(); check.grab_focus()
Gtk.main()
