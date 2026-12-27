#!/usr/bin/env python3
"""Record what a program writes to a terminal while keys are sent to it.

usage: tui_record.py OUT.cast COLUMNSxROWS STEPS -- command [args...]

The recording is what the tests of `auri-terminal` replay: one JSON object
a line, {"size": [columns, rows]} first, then {"key": name} for each key
sent and {"out": base64} for what the program wrote after it, each with
"at", the seconds since the recording began. STEPS is a
file of lines: `wait SECONDS`, `watch SECONDS` (what the program writes
meanwhile is kept piece by piece, as it came), `press NAME` (a key whose
answer is not waited for: a `watch` follows), `key NAME` (Up, Down, Tab, Return, Escape,
F1..F12, ctrl+x, alt+x, or one character), `type TEXT`. The recorder plays
the terminal: it answers the questions programs ask one (where the cursor
is, what kind of terminal it is), following the screen with pyte.
"""
import base64
import fcntl
import json
import os
import pty
import re
import select
import struct
import sys
import termios
import time

import pyte

KEYS = {
    "Return": "\r", "Tab": "\t", "Escape": "\x1b", "BackSpace": "\x7f", "space": " ",
    "Up": "\x1b[A", "Down": "\x1b[B", "Right": "\x1b[C", "Left": "\x1b[D",
    "Home": "\x1b[H", "End": "\x1b[F", "Insert": "\x1b[2~", "Delete": "\x1b[3~",
    "Prior": "\x1b[5~", "Next": "\x1b[6~", "shift+Tab": "\x1b[Z",
    "F1": "\x1bOP", "F2": "\x1bOQ", "F3": "\x1bOR", "F4": "\x1bOS", "F5": "\x1b[15~",
    "F6": "\x1b[17~", "F7": "\x1b[18~", "F8": "\x1b[19~", "F9": "\x1b[20~", "F10": "\x1b[21~",
    "F11": "\x1b[23~", "F12": "\x1b[24~",
}
# The arrow keys and Home and End while a program asked for the application's forms.
APPLICATION = {"Up": "\x1bOA", "Down": "\x1bOB", "Right": "\x1bOC", "Left": "\x1bOD", "Home": "\x1bOH", "End": "\x1bOF"}


def key_bytes(name, application):
    if application and name in APPLICATION:
        return APPLICATION[name]
    if name in KEYS:
        return KEYS[name]
    if name.startswith("ctrl+") and len(name) == 6:
        return chr(ord(name[5].upper()) & 0x1F)
    if name.startswith("alt+"):
        return "\x1b" + key_bytes(name[4:], application)
    return name


def main():
    out_path, size, steps_path = sys.argv[1:4]
    command = sys.argv[sys.argv.index("--") + 1:]
    columns, rows = (int(n) for n in size.split("x"))
    pid, fd = pty.fork()
    if pid == 0:
        fcntl.ioctl(0, termios.TIOCSWINSZ, struct.pack("HHHH", rows, columns, 0, 0))
        os.environ.update(TERM="xterm-256color", COLUMNS=str(columns), LINES=str(rows), COLORTERM="truecolor")
        os.execvp(command[0], command)
    screen = pyte.Screen(columns, rows)
    stream = pyte.ByteStream(screen)
    application = False
    out = open(out_path, "w")
    out.write(json.dumps({"size": [columns, rows]}) + "\n")
    began = time.monotonic()

    def at():
        return round(time.monotonic() - began, 3)

    def pump(settle):
        """What the program writes until it has been quiet for `settle` seconds."""
        nonlocal application
        got = b""
        first = None
        # A program that never stops writing (a clock, a meter) is not waited for.
        until = time.monotonic() + settle + 2.0
        while time.monotonic() < until:
            ready, _, _ = select.select([fd], [], [], settle)
            if not ready:
                break
            try:
                data = os.read(fd, 65536)
            except OSError:
                data = b""
            if not data:
                break
            got += data
            first = first if first is not None else at()
            try:
                stream.feed(data)
            except Exception:
                # pyte does not know every sequence; it is only asked where the cursor is.
                pass
            # The questions a program asks of its terminal.
            for _ in re.findall(rb"\x1b\[6n", data):
                os.write(fd, b"\x1b[%d;%dR" % (screen.cursor.y + 1, screen.cursor.x + 1))
            if re.search(rb"\x1b\[(0)?c", data):
                os.write(fd, b"\x1b[?62;22c")
            if b"\x1b[?1h" in data:
                application = True
            if b"\x1b[?1l" in data:
                application = False
        if got:
            out.write(json.dumps({"out": base64.b64encode(got).decode(), "at": first}) + "\n")
        return got

    pump(1.0)
    for line in open(steps_path):
        line = line.rstrip("\n")
        if not line or line.startswith("#"):
            continue
        verb, _, rest = line.partition(" ")
        if verb == "wait":
            pump(float(rest))
            continue
        if verb == "watch":
            # What the program writes by itself, piece by piece as it comes.
            end = time.monotonic() + float(rest)
            while time.monotonic() < end:
                pump(0.03)
            continue
        if verb in ("key", "press"):
            out.write(json.dumps({"key": rest, "at": at()}) + "\n")
            os.write(fd, key_bytes(rest, application).encode())
            if verb == "press":
                # What it makes the program write is for a `watch` that follows.
                continue
        elif verb == "type":
            for c in rest:
                out.write(json.dumps({"key": c, "at": at()}) + "\n")
                os.write(fd, c.encode())
                pump(0.15)
            continue
        pump(0.4)
    out.close()
    try:
        os.kill(pid, 9)
    except OSError:
        pass


if __name__ == "__main__":
    main()
