#!/usr/bin/env python3
"""GTK 3 fixture: things that happen away from the focus — a status bar text, a message bar, a progress bar, an announcement. Test fixture only."""
import gi
gi.require_version("Gtk", "3.0")
gi.require_version("Atk", "1.0")
from gi.repository import Gtk, GLib, Atk

win = Gtk.Window(title="Auri GTK3 Notices"); win.set_default_size(600, 400)
win.connect("destroy", Gtk.main_quit)
box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6); win.add(box)
bar = Gtk.InfoBar(); bar.set_message_type(Gtk.MessageType.WARNING); bar.set_no_show_all(True)
bar_label = Gtk.Label(label="Disk almost full"); bar_label.show(); bar.get_content_area().add(bar_label); box.add(bar)
row = Gtk.Box(spacing=6); box.add(row)
save = Gtk.Button(label="Save"); warn = Gtk.Button(label="Warn"); work = Gtk.Button(label="Work"); tell = Gtk.Button(label="Announce")
for b in (save, warn, work, tell):
    row.add(b)
progress = Gtk.ProgressBar(); progress.get_accessible().set_name("Copying"); box.add(progress)
status = Gtk.Statusbar(); box.pack_end(status, False, False, 0)
count = [0]


def on_save(*_):
    count[0] += 1
    status.push(0, "Saved %d files" % count[0])


def on_work(*_):
    def step():
        f = min(1.0, progress.get_fraction() + 0.1); progress.set_fraction(f)
        return f < 1.0
    progress.set_fraction(0.0); GLib.timeout_add(200, step)


def on_tell(*_):
    if hasattr(Atk.Object, "__gsignals__") or True:
        try:
            tell.get_accessible().emit("notification", "Three new messages", 0)
        except Exception:
            tell.get_accessible().emit("announcement", "Three new messages")


save.connect("clicked", on_save); warn.connect("clicked", lambda *_: bar.show())
work.connect("clicked", on_work); tell.connect("clicked", on_tell)
win.show_all(); save.grab_focus(); Gtk.main()
