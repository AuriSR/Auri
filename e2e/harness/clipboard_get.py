#!/usr/bin/env python3
"""Print the text on the X11 clipboard (test helper; isolated session only)."""
import os, sys
if not os.environ.get("AURI_E2E_ROOT"):
    sys.exit("not inside the isolated session")
import gi
gi.require_version("Gtk", "3.0")
from gi.repository import Gtk, Gdk, GLib
clip = Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD)
def got(_clip, text):
    print(text if text is not None else "(empty)")
    Gtk.main_quit()
clip.request_text(got)
GLib.timeout_add(3000, lambda: (print("(timeout)"), Gtk.main_quit()))
Gtk.main()
