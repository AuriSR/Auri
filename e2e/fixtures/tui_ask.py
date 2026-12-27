#!/usr/bin/env python3
"""A stand-in for the box the assistants for the command line take a question
in: drawn in the terminal's own screen, the terminal's cursor hidden and one
of its own in reverse, the text parted at its words, all of it drawn anew for
every key, and a row of help below. With `cursor` the terminal's own cursor
is shown in the box instead. It asks nothing of any service.

usage: tui_ask.py [cursor] [TEXT]"""
import os
import shutil
import sys
import termios
import tty

HINT = 'Try "fix the tests"'


def rows_of(text, width):
    """Where each row of `text` begins: parted after a blank where there is one."""
    starts = [0]
    while len(text) - starts[-1] > width:
        cut = text.rfind(" ", starts[-1], starts[-1] + width) + 1
        starts.append(cut if cut > starts[-1] else starts[-1] + width)
    return starts


def main():
    arguments = sys.argv[1:]
    shown = arguments[:1] == ["cursor"]
    text = " ".join(arguments[shown:])
    at, below = len(text), 0
    width = shutil.get_terminal_size().columns
    fd = sys.stdin.fileno()
    old = termios.tcgetattr(fd)
    tty.setraw(fd)

    def draw():
        nonlocal below
        hint = "" if text else HINT
        whole = (text or hint) + " "
        starts = rows_of(whole, width - 6)
        row = max(i for i, start in enumerate(starts) if start <= at)
        out = "\x1b[?2026h\x1b[?25l" + ("\x1b[%dA" % below if below else "") + "\r\x1b[J\u256d" + "\u2500" * (width - 2) + "\u256e\r\n"
        for i, start in enumerate(starts):
            part = whole[start:starts[i + 1] if i + 1 < len(starts) else None]
            pad = " " * (width - 6 - len(part))
            if i == row and not shown:
                place = at - start
                part = part[:place] + "\x1b[7m" + part[place] + "\x1b[27m" + part[place + 1:]
            out += "\u2502 " + ("> " if i == 0 else "  ") + part + pad + "\u2502\r\n"
        out += "\u2570" + "\u2500" * (width - 2) + "\u256f\r\n  ? for help"
        below = len(starts) + 2
        if shown:
            out += "\x1b[%dA\r\x1b[%dC\x1b[?25h" % (len(starts) + 1 - row, 4 + at - starts[row])
            below = row + 1
        os.write(1, (out + "\x1b[?2026l").encode())

    try:
        draw()
        while True:
            keys = os.read(fd, 64).decode(errors="replace")
            while keys:
                if keys[0] in "\x7f\b":
                    text, at, keys = text[:max(0, at - 1)] + text[at:], max(0, at - 1), keys[1:]
                elif keys.startswith("\x1b\x7f"):
                    begin = len(text[:at].rstrip().rpartition(" ")[0])
                    begin += 1 if begin else 0
                    text, at, keys = text[:begin] + text[at:], begin, keys[2:]
                elif keys.startswith("\x1b[3~"):
                    text, keys = text[:at] + text[at + 1:], keys[4:]
                elif keys.startswith(("\x1b[D", "\x1bOD")):
                    at, keys = max(0, at - 1), keys[3:]
                elif keys.startswith(("\x1b[C", "\x1bOC")):
                    at, keys = min(len(text), at + 1), keys[3:]
                elif keys.startswith(("\x1b[H", "\x1bOH")):
                    at, keys = 0, keys[3:]
                elif keys.startswith(("\x1b[F", "\x1bOF")):
                    at, keys = len(text), keys[3:]
                elif keys[0] == "\x03":
                    return
                elif keys[0] == "\x1b":
                    keys = ""
                else:
                    text, at, keys = text[:at] + keys[0] + text[at:], at + 1, keys[1:]
            draw()
    finally:
        termios.tcsetattr(fd, termios.TCSADRAIN, old)
        os.write(1, b"\x1b[?25h\r\n")


main()
