#!/usr/bin/env python3
"""Print every accessibility event of the isolated session, one per line:
time, event type, the two details, the source as role|name, and the object or
text the event carries.

Exploration tool for finding out what a toolkit really reports before writing
code that depends on it. Run it through probe.sh, inside e2e/harness/session.sh.
It registers as an assistive technology on the session's private bus only.
"""
import os, sys
if not os.environ.get("AURI_E2E_ROOT"):
    sys.exit("%s: not inside the isolated session (use e2e/harness/session.sh)" % sys.argv[0])
import gi, time, sys
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi
t0 = time.time()
# PROBE_ALL=1 also prints text and children changes (needed to see what happens away from the focus).
SKIP = ("object:bounds-changed", "object:visible-data-changed", "object:text-attributes-changed") if os.environ.get("PROBE_ALL") else (
    "object:children-changed", "object:bounds-changed", "object:text-", "object:visible-data-changed",
    "object:state-changed:visible", "object:attributes-changed", "object:text-attributes-changed")
def desc(o):
    try:
        return "%s|%s" % (o.get_role_name(), o.get_name())
    except Exception as e:
        return "?|?"
def on(ev):
    t = ev.type
    if t.startswith(SKIP):
        return
    extra = ""
    try:
        v = ev.any_data
        if isinstance(v, Atspi.Accessible):
            extra = " any=[%s]" % desc(v)
        elif v is not None and not isinstance(v, (int,)):
            s = str(v)
            if s and s != "0":
                extra = " any=%r" % s[:60]
    except Exception:
        pass
    print("%7.3f %-48s d1=%d d2=%d src=[%s]%s" % (time.time() - t0, t, ev.detail1, ev.detail2, desc(ev.source), extra), flush=True)
l = Atspi.EventListener.new(on)
for t in ("object:", "window:", "focus:"):
    l.register(t)
Atspi.event_main()
