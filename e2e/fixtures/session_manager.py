#!/usr/bin/env python3
"""A desktop's session manager as MATE's and GNOME's are on the bus (org.gnome.SessionManager), for the
test of Auri started as the desktop's screen reader: it registers clients, prints what they do, and its
Emit method sends one of ClientPrivate's signals to the Auri registered last (other clients, the
accessibility bus's launcher among them, are served and not told of). With --notify PATH: a
stand-in for systemd's notification socket instead, printing each datagram. Test fixture only."""
import socket
import sys

from gi.repository import Gio, GLib

NAME = "org.gnome.SessionManager"
PATH = "/org/gnome/SessionManager"
CLIENT = "org.gnome.SessionManager.ClientPrivate"
XML = f"""<node>
<interface name='{NAME}'>
<method name='RegisterClient'><arg type='s' direction='in'/><arg type='s' direction='in'/><arg type='o' direction='out'/></method>
<method name='UnregisterClient'><arg type='o' direction='in'/></method>
<method name='Emit'><arg type='s' direction='in'/></method>
</interface>
<interface name='{CLIENT}'>
<method name='EndSessionResponse'><arg type='b' direction='in'/><arg type='s' direction='in'/></method>
<signal name='Stop'/><signal name='QueryEndSession'><arg type='u'/></signal>
<signal name='EndSession'><arg type='u'/></signal><signal name='CancelEndSession'><arg type='u'/></signal>
</interface></node>"""


def say(text):
    print(text, flush=True)


def manager():
    info = Gio.DBusNodeInfo.new_for_xml(XML)
    clients = {}

    def call(conn, sender, path, interface, method, parameters, invocation):
        args = parameters.unpack()
        if method == "RegisterClient":
            client = f"{PATH}/Client{len(clients) + 1}"
            clients[client] = args
            conn.register_object(client, info.interfaces[1], call, None, None)
            if args[0] == "auri.desktop":
                say(f"registered {args[0]} with startup ID {args[1]}")
            return invocation.return_value(GLib.Variant("(o)", (client,)))
        if method == "UnregisterClient":
            say(f"unregistered the client with startup ID {clients.get(args[0], ('', '?'))[1]}")
        elif method == "EndSessionResponse":
            say(f"answered {'ok' if args[0] else 'not ok'} {args[1]!r}")
        elif method == "Emit":
            body = None if args[0] == "Stop" else GLib.Variant("(u)", (0,))
            auri = [c for c, (app, _) in clients.items() if app == "auri.desktop"][-1]
            conn.emit_signal(None, auri, CLIENT, args[0], body)
            say(f"sent {args[0]}")
        invocation.return_value(None)

    Gio.bus_own_name(
        Gio.BusType.SESSION,
        NAME,
        Gio.BusNameOwnerFlags.NONE,
        lambda conn, name: conn.register_object(PATH, info.interfaces[0], call, None, None),
        lambda conn, name: say("ready"),
        None,
    )
    GLib.MainLoop().run()


def notify(path):
    s = socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM)
    s.bind(path)
    say("ready")
    while True:
        say(s.recv(4096).decode().replace("\n", " "))


if __name__ == "__main__":
    notify(sys.argv[2]) if sys.argv[1:2] == ["--notify"] else manager()
