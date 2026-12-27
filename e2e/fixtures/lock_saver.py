#!/usr/bin/env python3
"""A screen saver of the session, as MATE's is on the bus, for the lock screen test: Lock makes it
active and runs its unlock dialog as its child, as mate-screensaver runs mate-screensaver-dialog;
SetActive false ends both. With --dialog: the unlock dialog. Test fixture only."""
import subprocess
import sys

import gi
from gi.repository import Gio, GLib

NAME = "org.mate.ScreenSaver"
PATH = "/org/mate/ScreenSaver"
XML = f"""<node><interface name='{NAME}'>
<method name='GetActive'><arg type='b' direction='out'/></method>
<method name='SetActive'><arg type='b' direction='in'/></method>
<method name='Lock'/>
<signal name='ActiveChanged'><arg type='b'/></signal>
</interface></node>"""


def dialog():
    gi.require_version("Gtk", "3.0")
    from gi.repository import Gtk

    win = Gtk.Window(title="Unlock")
    win.connect("destroy", Gtk.main_quit)
    box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6, margin=12)
    win.add(box)
    box.add(Gtk.Label(label="Enter your password"))
    password = Gtk.Entry()
    password.set_visibility(False)
    password.get_accessible().set_name("Password")
    box.add(password)
    win.show_all()
    password.grab_focus()
    Gtk.main()


def saver():
    state = {"active": False, "dialog": None}

    def set_active(conn, on):
        if on != state["active"]:
            state["active"] = on
            conn.emit_signal(None, PATH, NAME, "ActiveChanged", GLib.Variant("(b)", (on,)))

    def call(conn, sender, path, interface, method, parameters, invocation):
        if method == "GetActive":
            return invocation.return_value(GLib.Variant("(b)", (state["active"],)))
        if method == "Lock":
            set_active(conn, True)
            if state["dialog"] is None:
                state["dialog"] = subprocess.Popen(["mate-screensaver-dialog", __file__, "--dialog"], executable=sys.executable)
        elif method == "SetActive":
            (on,) = parameters.unpack()
            if not on and state["dialog"] is not None:
                state["dialog"].terminate()
                state["dialog"].wait()
                state["dialog"] = None
            set_active(conn, on)
        invocation.return_value(None)

    info = Gio.DBusNodeInfo.new_for_xml(XML)
    Gio.bus_own_name(
        Gio.BusType.SESSION,
        NAME,
        Gio.BusNameOwnerFlags.NONE,
        lambda conn, name: conn.register_object(PATH, info.interfaces[0], call, None, None),
        lambda conn, name: print("ready", flush=True),
        None,
    )
    GLib.MainLoop().run()


if __name__ == "__main__":
    dialog() if "--dialog" in sys.argv else saver()
