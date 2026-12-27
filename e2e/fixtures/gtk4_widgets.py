#!/usr/bin/env python3
"""GTK 4 fixture: controls whose state, value, or selection changes while they have focus. Test fixture only."""
import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, Gio, GLib


def labelled(text, widget):
    row = Gtk.Box(spacing=6)
    label = Gtk.Label.new_with_mnemonic(text)
    label.set_mnemonic_widget(widget)
    row.append(label); row.append(widget)
    return row


def on_activate(app):
    win = Gtk.ApplicationWindow(application=app, title="Auri GTK4 Widgets")
    win.set_default_size(700, 700)
    outer = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
    win.set_child(outer)

    for name in ("new", "open", "one", "two", "copy", "paste"):
        win.add_action(Gio.SimpleAction.new(name, None))
    wrap = Gio.SimpleAction.new_stateful("wrap", None, GLib.Variant.new_boolean(False))
    wrap.connect("activate", lambda a, _: a.set_state(GLib.Variant.new_boolean(not a.get_state().get_boolean())))
    win.add_action(wrap)
    file_menu = Gio.Menu()
    file_menu.append("New", "win.new"); file_menu.append("Open…", "win.open"); file_menu.append("Word wrap", "win.wrap")
    recent = Gio.Menu(); recent.append("one.txt", "win.one"); recent.append("two.txt", "win.two")
    file_menu.append_submenu("Recent", recent)
    edit_menu = Gio.Menu(); edit_menu.append("Copy", "win.copy"); edit_menu.append("Paste", "win.paste")
    menu = Gio.Menu(); menu.append_submenu("_File", file_menu); menu.append_submenu("_Edit", edit_menu)
    outer.append(Gtk.PopoverMenuBar.new_from_model(menu))

    box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6)
    for m in ("top", "bottom", "start", "end"):
        getattr(box, "set_margin_" + m)(12)
    outer.append(box)

    check = Gtk.CheckButton(label="Play sound"); box.append(check)
    box.append(Gtk.ToggleButton(label="Bold"))
    box.append(labelled("_Wi-Fi", Gtk.Switch()))

    billing = Gtk.Frame(label="Billing"); bb = Gtk.Box(spacing=6); billing.set_child(bb)
    monthly = Gtk.CheckButton(label="Monthly"); yearly = Gtk.CheckButton(label="Yearly")
    yearly.set_group(monthly); monthly.set_active(True)
    bb.append(monthly); bb.append(yearly); box.append(billing)

    volume = Gtk.Scale.new_with_range(Gtk.Orientation.HORIZONTAL, 0, 100, 10); volume.set_value(40); volume.set_hexpand(True)
    box.append(labelled("_Volume", volume))
    copies = Gtk.SpinButton.new_with_range(1, 10, 1); copies.set_value(2)
    box.append(labelled("_Copies", copies))
    language = Gtk.DropDown.new_from_strings(["English", "Turkish", "German"])
    box.append(labelled("_Language", language))

    expander = Gtk.Expander(label="Advanced"); expander.set_child(Gtk.CheckButton(label="Verbose")); box.append(expander)

    notebook = Gtk.Notebook()
    for title in ("General", "Privacy", "About"):
        notebook.append_page(Gtk.Label(label=title + " page"), Gtk.Label(label=title))
    box.append(notebook)

    files = Gtk.ListBox(); files.update_property([Gtk.AccessibleProperty.LABEL], ["Files"])
    for name in ("report.odt", "notes.txt", "main.rs"):
        files.append(Gtk.Label(label=name, xalign=0))
    box.append(files)

    row = Gtk.Box(spacing=6)
    apply_button = Gtk.Button(label="Apply"); reset = Gtk.Button(label="Reset")
    row.append(apply_button); row.append(reset); box.append(row)

    def applied(*_):
        apply_button.set_label("Applied")
        reset.set_sensitive(False)

    apply_button.connect("clicked", applied)
    win.present(); check.grab_focus()


app = Gtk.Application(application_id="org.auri.fixture.gtk4widgets")
app.connect("activate", on_activate)
app.run([])
