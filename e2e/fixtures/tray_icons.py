#!/usr/bin/env python3
"""Two programs with an icon in the system tray, one of each protocol. Test fixture only.

usage: tray_icons.py old|new
  old: a window that the panel takes in (GtkStatusIcon); it is clicked.
  new: an object on the session bus that has a menu and nothing else (libayatana-appindicator).
Writes "ready" once the icon can be found, and what is done with it."""
import gi, sys
gi.require_version("Gtk", "3.0")
from gi.repository import GLib, Gtk


def done(what):
    print(f"{sys.argv[1]}: {what}", flush=True)


def item(menu, label, kind=Gtk.MenuItem):
    entry = kind(label=label)
    entry.set_use_underline(True)
    menu.append(entry)
    return entry


if sys.argv[1] == "old":
    icon = Gtk.StatusIcon.new_from_icon_name("dialog-information")
    icon.set_title("Mail, 3 new")
    icon.connect("activate", lambda *_: done("left click"))
    icon.connect("popup-menu", lambda *_: done("right click"))
    # The panel has taken it in.
    icon.connect("notify::embedded", lambda *_: print("ready", flush=True))
else:
    gi.require_version("AyatanaAppIndicator3", "0.1")
    from gi.repository import AyatanaAppIndicator3 as Indicators
    menu, more = Gtk.Menu(), Gtk.Menu()
    online = item(menu, "_Online", Gtk.CheckMenuItem)
    online.set_active(True)
    online.connect("toggled", lambda entry: done(f"online: {entry.get_active()}"))
    menu.append(Gtk.SeparatorMenuItem())
    item(menu, "_Rooms").set_submenu(more)
    item(more, "Friends").connect("activate", lambda *_: done("Friends"))
    item(menu, "Call").set_sensitive(False)
    menu.show_all()
    icon = Indicators.Indicator.new("chat", "dialog-warning", Indicators.IndicatorCategory.COMMUNICATIONS)
    icon.set_title("Chat")
    icon.set_status(Indicators.IndicatorStatus.ACTIVE)
    icon.set_menu(menu)
    # It registers by itself with a tray that comes.
    GLib.idle_add(lambda: print("ready", flush=True))
Gtk.main()
