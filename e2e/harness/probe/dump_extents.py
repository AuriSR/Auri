#!/usr/bin/env python3
"""Dump what the applications in the isolated session say about where things
are: the rectangle of every object that is showing, in window and in screen
coordinates, and for objects with text the rectangle of their first lines and
of single characters. Never prints text content, only its length.

usage: dump_extents.py [application name contains] [maximum depth]
Exploration tool for flat review. Run it inside e2e/harness/session.sh, after
the application has started.
"""
import os, sys
if not os.environ.get("AURI_E2E_ROOT"):
    sys.exit("%s: not inside the isolated session (use e2e/harness/session.sh)" % sys.argv[0])
import gi
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi
WINDOW, SCREEN = Atspi.CoordType.WINDOW, Atspi.CoordType.SCREEN
def rect(r):
    return "%d,%d %dx%d" % (r.x, r.y, r.width, r.height)
def extents(o, kind):
    try: return rect(o.get_extents(kind))
    except Exception as e: return "error"
def text_report(o, depth):
    pad = "  " * (depth + 1)
    try:
        n = Atspi.Text.get_character_count(o); caret = Atspi.Text.get_caret_offset(o)
    except Exception:
        return
    print("%stext: %d characters, caret %d" % (pad, n, caret))
    if n <= 0: return
    offset, lines = 0, 0
    while offset < n and lines < 400:
        try:
            line = Atspi.Text.get_string_at_offset(o, offset, Atspi.TextGranularity.LINE)
        except Exception as e:
            print("%sline at %d: error" % (pad, offset)); break
        if line.end_offset <= offset: break
        if lines < 3 or line.end_offset >= n:
            try: whole = rect(Atspi.Text.get_range_extents(o, line.start_offset, line.end_offset, WINDOW))
            except Exception: whole = "error"
            try: first = rect(Atspi.Text.get_character_extents(o, line.start_offset, WINDOW))
            except Exception: first = "error"
            print("%sline %d: %d..%d range [%s] first character [%s]" % (pad, lines, line.start_offset, line.end_offset, whole, first))
        offset = line.end_offset; lines += 1
    print("%slines: %d" % (pad, lines))
    try:
        r = o.get_extents(WINDOW)
        print("%soffset at top left: %d, at bottom right: %d" % (pad,
            Atspi.Text.get_offset_at_point(o, r.x + 2, r.y + 2, WINDOW),
            Atspi.Text.get_offset_at_point(o, r.x + r.width - 2, r.y + r.height - 2, WINDOW)))
    except Exception:
        print("%soffset at point: error" % pad)
def dump(o, depth, maxd):
    try:
        role = o.get_role_name(); name = o.get_name() or ""; n = o.get_child_count()
        states = o.get_state_set()
    except Exception:
        print("  " * depth + "?"); return
    if depth > 1 and not states.contains(Atspi.StateType.SHOWING): return
    print("%s[%s] name %d characters, window [%s] screen [%s]" % ("  " * depth, role, len(name), extents(o, WINDOW), extents(o, SCREEN)))
    if "Text" in o.get_interfaces(): text_report(o, depth)
    if depth >= maxd: return
    for i in range(min(n, 40)):
        try: dump(o.get_child_at_index(i), depth + 1, maxd)
        except Exception: pass
desk = Atspi.get_desktop(0)
want = sys.argv[1] if len(sys.argv) > 1 else ""
for i in range(desk.get_child_count()):
    app = desk.get_child_at_index(i)
    try:
        if want and want not in (app.get_name() or ""): continue
    except Exception: continue
    dump(app, 0, int(sys.argv[2]) if len(sys.argv) > 2 else 40)
