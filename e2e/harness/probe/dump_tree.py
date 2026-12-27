#!/usr/bin/env python3
"""Dump the accessibility tree of the applications in the isolated session:
role, name, the states that matter for presentation, interfaces, relations.

usage: dump_tree.py [application name contains] [maximum depth]
Exploration tool. Run it inside e2e/harness/session.sh, after the application
has started (probe.sh does that with DUMP=1).
"""
import os, sys
if not os.environ.get("AURI_E2E_ROOT"):
    sys.exit("%s: not inside the isolated session (use e2e/harness/session.sh)" % sys.argv[0])
import gi, sys
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi
KEEP = {"focusable","focused","checked","checkable","expandable","expanded","selected","selectable","has-popup","editable","multi-line","showing"}
def states(o):
    try:
        return ",".join(sorted(s.value_nick for s in o.get_state_set().get_states() if s.value_nick in KEEP and s.value_nick != "showing"))
    except Exception: return "?"
def rels(o):
    out=[]
    try:
        for r in o.get_relation_set():
            t=r.get_relation_type().value_nick
            names=[r.get_target(i).get_name() for i in range(r.get_n_targets())]
            out.append("%s->%s" % (t, names))
    except Exception: pass
    return " ".join(out)
def ifaces(o):
    try: return ",".join(i for i in o.get_interfaces() if i in ("Selection","Value","Text","Action","Table","EditableText"))
    except Exception: return ""
def dump(o, depth, maxd):
    try:
        role=o.get_role_name(); name=o.get_name(); n=o.get_child_count()
    except Exception as e:
        print("  "*depth+"?"); return
    extra=""
    try:
        a=o.get_attributes()
        keep={k:v for k,v in (a or {}).items() if k in ("level","posinset","setsize","xml-roles","tag","toolkit")}
        if keep: extra+=" attrs=%s"%keep
    except Exception: pass
    try:
        d=o.get_description()
        if d: extra+=" desc=%r"%d
    except Exception: pass
    print("%s[%s] %r {%s} if=%s %s%s" % ("  "*depth, role, name, states(o), ifaces(o), rels(o), extra))
    if depth>=maxd: return
    for i in range(min(n, 40)):
        try: dump(o.get_child_at_index(i), depth+1, maxd)
        except Exception: pass
desk=Atspi.get_desktop(0)
want=sys.argv[1] if len(sys.argv)>1 else ""
for i in range(desk.get_child_count()):
    app=desk.get_child_at_index(i)
    try:
        if want and want not in (app.get_name() or ""): continue
    except Exception: continue
    dump(app, 0, int(sys.argv[2]) if len(sys.argv)>2 else 12)
