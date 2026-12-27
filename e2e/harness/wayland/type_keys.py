#!/usr/bin/env python3
"""Type keys on the keyboard of the test helper (auri-inputd-bench).

The test helper has no keyboard of the kernel: what is typed on "its
keyboard" is written to its bench socket as lines, "key CODE 1" for a press
and "key CODE 0" for a release, CODE being the key's code in the kernel.
This program writes them for keys named as the X11 scenarios name theirs
(`Tab`, `Down`, `shift+Tab`, `Insert+t`, `alt+Down`), so that one list of
steps serves both kinds of session.

usage: type_keys.py BENCH_SOCKET [--hold SECONDS] KEY...
  KEY is one key or a chord joined with `+`; the last part is pressed while
  the parts before it are held, and `*N` after it presses it N times while
  they are (`Insert+t*2`: the title, twice). `--hold` keeps each key down
  that long (default 0.04 s). Waits a little between keys.
"""
import socket
import sys
import time

CODES = {
    "escape": 1, "minus": 12, "equal": 13, "backspace": 14, "tab": 15, "return": 28, "enter": 28,
    "ctrl": 29, "control": 29, "control_l": 29, "semicolon": 39, "apostrophe": 40, "grave": 41,
    "shift": 42, "shift_l": 42, "backslash": 43, "comma": 51, "period": 52, "slash": 53, "shift_r": 54,
    "alt": 56, "alt_l": 56, "space": 57, "caps_lock": 58, "num_lock": 69, "scroll_lock": 70,
    "kp_7": 71, "kp_8": 72, "kp_9": 73, "kp_subtract": 74, "kp_4": 75, "kp_5": 76, "kp_6": 77, "kp_add": 78,
    "kp_1": 79, "kp_2": 80, "kp_3": 81, "kp_0": 82, "kp_insert": 82, "kp_decimal": 83, "kp_enter": 96,
    "control_r": 97, "kp_divide": 98, "alt_r": 100, "home": 102, "up": 103, "prior": 104, "page_up": 104,
    "left": 105, "right": 106, "end": 107, "down": 108, "next": 109, "page_down": 109, "insert": 110,
    "delete": 111, "super": 125, "super_l": 125, "menu": 127, "applications": 127,
    "f1": 59, "f2": 60, "f3": 61, "f4": 62, "f5": 63, "f6": 64, "f7": 65, "f8": 66, "f9": 67, "f10": 68, "f11": 87, "f12": 88,
}
# The letters and digits where a keyboard has them (the layout of the test session is the American one).
for row, first in (("qwertyuiop", 16), ("asdfghjkl", 30), ("zxcvbnm", 44)):
    for place, letter in enumerate(row):
        CODES[letter] = first + place
for place, digit in enumerate("1234567890"):
    CODES[digit] = 2 + place


def code(name):
    try:
        return CODES[name.lower()]
    except KeyError:
        sys.exit(f"type_keys: no key named {name!r}")


def main():
    arguments = sys.argv[1:]
    if not arguments:
        sys.exit(__doc__)
    bench, arguments = arguments[0], arguments[1:]
    hold = 0.04
    if arguments[:1] == ["--hold"]:
        hold, arguments = float(arguments[1]), arguments[2:]
    link = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    link.connect(bench)

    def send(key, down):
        link.sendall(f"key {key} {1 if down else 0}\n".encode())
        time.sleep(0.02)

    for chord in arguments:
        chord, _, times = chord.partition("*")
        keys = [code(part) for part in chord.split("+")]
        for key in keys[:-1]:
            send(key, True)
        for _ in range(int(times or 1)):
            send(keys[-1], True)
            time.sleep(hold)
            send(keys[-1], False)
            time.sleep(0.06)
        for key in reversed(keys[:-1]):
            send(key, False)
        time.sleep(0.05)
    # What was written is read before the connection ends.
    time.sleep(0.05)


if __name__ == "__main__":
    main()
