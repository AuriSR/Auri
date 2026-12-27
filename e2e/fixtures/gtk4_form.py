#!/usr/bin/env python3
"""GTK 4 fixture: a small form with known names, roles and text. Test fixture only."""
import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, GLib

def on_activate(app):
    win = Gtk.ApplicationWindow(application=app, title="Auri GTK4 Fixture")
    win.set_default_size(600, 400)
    box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6)
    for m in ("top", "bottom", "start", "end"):
        getattr(box, "set_margin_" + m)(12)
    win.set_child(box)
    info = Gtk.Label(label="This text cannot take focus.\nSecond line of static text.", xalign=0)
    box.append(info)
    row = Gtk.Box(spacing=6)
    lbl = Gtk.Label.new_with_mnemonic("_Name:")
    entry = Gtk.Entry(hexpand=True); entry.set_text("Ada Lovelace")
    lbl.set_mnemonic_widget(entry)
    row.append(lbl); row.append(entry); box.append(row)
    pw = Gtk.PasswordEntry()
    pw.update_property([Gtk.AccessibleProperty.LABEL], ["Password"])
    pw.set_text("hunter2-secret"); box.append(pw)
    frame = Gtk.Frame(label="Notifications")
    fb = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
    c1 = Gtk.CheckButton(label="Play sound"); c1.set_active(True)
    c2 = Gtk.CheckButton(label="Show banner")
    fb.append(c1); fb.append(c2); frame.set_child(fb); box.append(frame)
    tv = Gtk.TextView(vexpand=True)
    tv.update_property([Gtk.AccessibleProperty.LABEL], ["Notes"])
    tv.get_buffer().set_text("First line of notes.\nSecond line has more words in it.\nThird line.")
    sw = Gtk.ScrolledWindow(); sw.set_child(tv); box.append(sw)
    btns = Gtk.Box(spacing=6)
    save = Gtk.Button(label="Save"); cancel = Gtk.Button(label="Cancel")
    unl = Gtk.Button.new_from_icon_name("document-open")
    for b in (save, cancel, unl): btns.append(b)
    box.append(btns)
    status = Gtk.Label(label="Ready", xalign=0); box.append(status)
    save.connect("clicked", lambda *_: status.set_text("Saved"))
    win.present(); entry.grab_focus()

app = Gtk.Application(application_id="org.auri.fixture.gtk4")
app.connect("activate", on_activate)
app.run([])
