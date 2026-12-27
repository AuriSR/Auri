#!/usr/bin/env python3
"""GTK 4 fixture: things that happen away from the focus — a status text, a message bar, a progress bar, an announcement. Test fixture only."""
import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, GLib


def on_activate(app):
    win = Gtk.ApplicationWindow(application=app, title="Auri GTK4 Notices"); win.set_default_size(600, 400)
    box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6); win.set_child(box)
    bar = Gtk.InfoBar(); bar.set_message_type(Gtk.MessageType.WARNING); bar.set_revealed(False)
    bar.add_child(Gtk.Label(label="Disk almost full")); box.append(bar)
    row = Gtk.Box(spacing=6); box.append(row)
    save = Gtk.Button(label="Save"); warn = Gtk.Button(label="Warn"); work = Gtk.Button(label="Work"); tell = Gtk.Button(label="Announce")
    for b in (save, warn, work, tell):
        row.append(b)
    progress = Gtk.ProgressBar(); progress.update_property([Gtk.AccessibleProperty.LABEL], ["Copying"]); box.append(progress)
    status = Gtk.Label(label="", xalign=0); status.set_accessible_role(Gtk.AccessibleRole.STATUS) if hasattr(status, "set_accessible_role") else None
    box.append(status)
    count = [0]

    def on_save(*_):
        count[0] += 1
        status.set_label("Saved %d files" % count[0])

    def on_work(*_):
        def step():
            f = min(1.0, progress.get_fraction() + 0.1); progress.set_fraction(f)
            return f < 1.0
        progress.set_fraction(0.0); GLib.timeout_add(200, step)

    def on_tell(*_):
        if hasattr(tell, "announce"):
            tell.announce("Three new messages", Gtk.AccessibleAnnouncementPriority.MEDIUM)

    save.connect("clicked", on_save); warn.connect("clicked", lambda *_: bar.set_revealed(True))
    work.connect("clicked", on_work); tell.connect("clicked", on_tell)
    win.present(); save.grab_focus()


app = Gtk.Application(application_id="org.auri.fixture.gtk4notices")
app.connect("activate", on_activate)
app.run([])
