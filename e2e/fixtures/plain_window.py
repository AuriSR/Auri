#!/usr/bin/env python3
"""A window that offers nothing through AT-SPI, as mpv's or a game's: drawn
on the X server directly. Titled "Plain game"; n gives it the title "Plain
game - level 2", q closes it.
"""
import os
import sys

from Xlib import X, XK, display

d = display.Display()
screen = d.screen()
window = screen.root.create_window(0, 0, 400, 300, 0, screen.root_depth, X.InputOutput, X.CopyFromParent,
	background_pixel=screen.white_pixel, event_mask=X.KeyPressMask | X.StructureNotifyMask)


def title(text):
	window.change_property(d.intern_atom("_NET_WM_NAME"), d.intern_atom("UTF8_STRING"), 8, text.encode())
	window.set_wm_name(text)
	d.flush()


title("Plain game")
window.set_wm_class("plain", "Plain")
window.change_property(d.intern_atom("_NET_WM_PID"), d.intern_atom("CARDINAL"), 32, [os.getpid()])
window.map()
d.flush()
keys = {XK.string_to_keysym(k): k for k in "nq"}
while True:
	event = d.next_event()
	if event.type != X.KeyPress:
		continue
	key = keys.get(d.keycode_to_keysym(event.detail, 0))
	if key == "n":
		title("Plain game - level 2")
	elif key == "q":
		window.destroy()
		d.flush()
		sys.exit(0)
