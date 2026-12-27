#!/usr/bin/env python3
"""Keep the desktop's own helpers out of the test session.

On a private session bus, a program that asks for a service that is not
running makes the bus start whatever the machine has installed for it: a
notification daemon of the user's desktop, which then shows a window of its
own in the test compositor (to say that it cannot run there) and takes the
focus from the program under test. This program owns those names itself,
and answers nothing: what is asked of them fails at once, as on a machine
that has no such service.

Prints "ready" once the names are owned.
"""
import gi

gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib  # noqa: E402

NAMES = ["org.freedesktop.Notifications", "org.xfce.Xfconf", "org.freedesktop.portal.Desktop"]


def main():
    loop = GLib.MainLoop()
    waiting = set(NAMES)

    def owned(_connection, name):
        waiting.discard(name)
        if not waiting:
            print("ready", flush=True)

    def lost(_connection, name):
        owned(None, name)  # another program has it: nothing will be started for it either

    for name in NAMES:
        Gio.bus_own_name(Gio.BusType.SESSION, name, Gio.BusNameOwnerFlags.NONE, None, owned, lost)
    loop.run()


if __name__ == "__main__":
    main()
