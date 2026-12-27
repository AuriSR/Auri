#!/usr/bin/env python3
"""A stand-in for a program that talks with the user in the terminal's own
screen, as the assistants for the command line do: a line to write in with a
cursor the program draws itself, a mark that turns while it works, an answer
that comes word by word, and a list to choose from with a mark before the
row the user is on. It asks nothing of any service."""
import os
import sys
import termios
import time
import tty


def w(text):
    sys.stdout.write(text)
    sys.stdout.flush()


def main():
    fd = sys.stdin.fileno()
    old = termios.tcgetattr(fd)
    tty.setcbreak(fd)
    try:
        w("\x1b[?25l\x1b[1mAssistant\x1b[0m ready\n")
        typed = ""

        def line():
            w("\r\x1b[K\x1b[36m> \x1b[0m" + typed + "\x1b[7m \x1b[0m")

        line()
        while True:
            key = os.read(fd, 1).decode(errors="ignore")
            if key in "\r\n":
                break
            typed = typed[:-1] if key == "\x7f" else typed + key
            line()
        w("\r\x1b[K\x1b[36m> \x1b[0m" + typed + "\n")
        for turn in range(8):
            w("\r\x1b[K\x1b[33m" + "|/-\\"[turn % 4] + " Working (%d)\x1b[0m" % turn)
            time.sleep(0.15)
        w("\r\x1b[K")
        for row in ["The first line of the answer", "comes word by word.", "Then a second line."]:
            for word in row.split(" "):
                w(word + " ")
                time.sleep(0.12)
            w("\n")
        items = ["Yes", "No", "Always"]
        at = 0

        def menu(first=False):
            if not first:
                w("\x1b[%dA" % len(items))
            for index, item in enumerate(items):
                w("\r\x1b[K" + ("\x1b[36m\u276f " if index == at else "  ") + item + "\x1b[0m\n")

        w("\x1b[1mKeep the change?\x1b[0m\n")
        menu(True)
        while True:
            key = os.read(fd, 3)
            if key == b"\x1b[B":
                at = min(at + 1, len(items) - 1)
            elif key == b"\x1b[A":
                at = max(at - 1, 0)
            elif key in (b"\r", b"\n"):
                break
            menu()
        w("Chose " + items[at] + "\n")
    finally:
        w("\x1b[?25h")
        termios.tcsetattr(fd, termios.TCSADRAIN, old)


main()
