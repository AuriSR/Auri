#!/usr/bin/env python3
"""GTK 3 fixture: a small form with known names, roles and text. Test fixture only."""
import gi, sys
gi.require_version("Gtk", "3.0")
from gi.repository import Gtk, GLib

win = Gtk.Window(title="Auri GTK3 Fixture")
win.set_default_size(600, 400)
box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6, margin=12)
win.add(box)
info = Gtk.Label(label="This text cannot take focus.\nSecond line of static text.")
info.set_xalign(0)
box.pack_start(info, False, False, 0)
row = Gtk.Box(spacing=6)
lbl = Gtk.Label.new_with_mnemonic("_Name:")
entry = Gtk.Entry(); entry.set_text("Ada Lovelace")
lbl.set_mnemonic_widget(entry)
row.pack_start(lbl, False, False, 0); row.pack_start(entry, True, True, 0)
box.pack_start(row, False, False, 0)
pw = Gtk.Entry(); pw.set_visibility(False); pw.set_text("hunter2-secret")
pw.get_accessible().set_name("Password")
box.pack_start(pw, False, False, 0)
frame = Gtk.Frame(label="Notifications")
fb = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, margin=6)
frame.add(fb)
c1 = Gtk.CheckButton(label="Play sound"); c1.set_active(True)
c2 = Gtk.CheckButton(label="Show banner")
fb.pack_start(c1, False, False, 0); fb.pack_start(c2, False, False, 0)
box.pack_start(frame, False, False, 0)
tv = Gtk.TextView(); tv.get_accessible().set_name("Notes")
tv.get_buffer().set_text("First line of notes.\nSecond line has more words in it.\nThird line.")
sw = Gtk.ScrolledWindow(); sw.add(tv); box.pack_start(sw, True, True, 0)
btns = Gtk.Box(spacing=6)
save = Gtk.Button(label="Save"); cancel = Gtk.Button(label="Cancel")
unl = Gtk.Button(); unl.set_image(Gtk.Image.new_from_icon_name("document-open", Gtk.IconSize.BUTTON))
btns.pack_start(save, False, False, 0); btns.pack_start(cancel, False, False, 0); btns.pack_start(unl, False, False, 0)
box.pack_start(btns, False, False, 0)
status = Gtk.Label(label="Ready"); status.set_xalign(0); box.pack_start(status, False, False, 0)
save.connect("clicked", lambda *_: status.set_text("Saved"))
win.connect("destroy", Gtk.main_quit)
win.show_all(); entry.grab_focus()
if "--freeze-on-banner" in sys.argv:
    # Block the main loop for a while right after the "Show banner" check box gains focus:
    # the focus event has been emitted, and the application then stops answering.
    import time
    def freeze(*_):
        GLib.idle_add(lambda: (time.sleep(4), False)[1])
        return False
    c2.connect("focus-in-event", freeze)
if "--flood" in sys.argv:
    n = [0]
    def tick():
        n[0] += 1; status.set_text("tick %d" % n[0]); return True
    GLib.timeout_add(1, tick)
if "--storm" in sys.argv:
    # as many text changes as the main loop can produce
    m = [0]
    def spin():
        m[0] += 1; status.set_text("storm %d" % m[0]); return True
    GLib.idle_add(spin)
Gtk.main()
