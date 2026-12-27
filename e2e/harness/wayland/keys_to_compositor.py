#!/usr/bin/env python3
"""The keys the key helper types, typed into the headless compositor of a test session.

On a real machine the helper types on a virtual keyboard of the kernel, which
the compositor reads as any keyboard. A test session has no input devices and
no access to them: there the test helper (auri-inputd-bench) writes what it
would type as lines, "out CODE 1|0", and this program hands each to the
compositor as a key of a keyboard, through Mutter's remote desktop interface
on the session bus. A window gets the keyboard, and becomes active, only
where the compositor has a keyboard at all: this program is what gives it one.

usage: keys_to_compositor.py [BENCH_SOCKET]
  With a socket: reads the lines the test helper writes there.
  Without: reads lines from standard input ("out CODE 1|0", or "key CODE"
  for a press and a release), for trying the compositor without a helper.
Prints "ready" once the compositor takes keys.
"""
import socket
import sys
import time

import gi

gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib  # noqa: E402

BUS_NAME = "org.gnome.Mutter.RemoteDesktop"


def session():
    bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
    for _ in range(100):  # the compositor may still be starting
        try:
            made = bus.call_sync(BUS_NAME, "/org/gnome/Mutter/RemoteDesktop", BUS_NAME, "CreateSession", None,
                                 GLib.VariantType("(o)"), Gio.DBusCallFlags.NONE, 2000, None)
            break
        except GLib.Error:
            time.sleep(0.1)
    else:
        sys.exit("keys_to_compositor: the compositor offers no remote desktop interface")
    path = made.unpack()[0]

    def call(method, parameters=None):
        return bus.call_sync(BUS_NAME, path, BUS_NAME + ".Session", method, parameters, None, Gio.DBusCallFlags.NONE, 2000, None)

    call("Start")
    # A headless compositor has no keyboard until a key comes this way, and
    # gives no window the keyboard before it has one: a Shift, pressed and
    # let go of, is its first key.
    for down in (True, False):
        call("NotifyKeyboardKeycode", GLib.Variant("(ub)", (42, down)))
        time.sleep(0.05)
    return call


def lines(source):
    if source is None:
        yield from sys.stdin
        return
    link = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    for _ in range(100):  # the test helper may still be starting
        try:
            link.connect(source)
            break
        except OSError:
            time.sleep(0.1)
    else:
        sys.exit(f"keys_to_compositor: no test helper at {source}")
    yield from link.makefile("r")


def main():
    call = session()
    print("ready", flush=True)
    for line in lines(sys.argv[1] if len(sys.argv) > 1 else None):
        words = line.split()
        try:
            if len(words) == 3 and words[0] == "out":
                call("NotifyKeyboardKeycode", GLib.Variant("(ub)", (int(words[1]), words[2] == "1")))
            elif len(words) == 2 and words[0] == "key":
                for down in (True, False):
                    call("NotifyKeyboardKeycode", GLib.Variant("(ub)", (int(words[1]), down)))
                    time.sleep(0.02)
        except (ValueError, GLib.Error) as error:
            print(f"keys_to_compositor: {line.strip()!r}: {error}", file=sys.stderr, flush=True)


if __name__ == "__main__":
    main()
