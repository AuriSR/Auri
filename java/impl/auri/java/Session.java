// One connection to Auri: the program as one application whose windows are
// those of every toolkit it runs. Auri's questions go to the toolkit whose
// object they are about.
package auri.java;

import java.util.ArrayList;
import java.util.List;

final class Session implements Link.Answers, Bridge.Teller {
    private final Link link;
    private final Ids ids = new Ids();
    private final List<Bridge> bridges = new ArrayList<Bridge>();
    private int running;
    private int idles;
    private boolean ended;
    /** Toolkits whose classes the agent cannot reach: not tried again. */
    private int never;

    Session(Link link, int toolkits) {
        this.link = link;
        begin(toolkits);
    }

    /** Begin following the toolkits that run and are not followed yet. */
    private synchronized void begin(int toolkits) {
        if (ended) {
            return;
        }
        int fresh = toolkits & ~running & ~never;
        if ((fresh & Agent.SWING) != 0) {
            add(Agent.SWING, "auri.java.swing.Swing");
        }
        if ((fresh & Agent.FX) != 0) {
            add(Agent.FX, "auri.java.fx.Fx");
        }
    }

    private void add(int toolkit, String name) {
        try {
            if (toolkit == Agent.FX) {
                Toolkits.reachFx(Session.class.getClassLoader());
            }
            // By name: a toolkit the program does not have is never looked for.
            Bridge bridge = (Bridge) Class.forName(name).getConstructor(Ids.class, Bridge.Teller.class).newInstance(ids, this);
            try {
                bridge.start();
            } catch (Throwable halfway) {
                // What it began to listen to is let go: the next try starts clean.
                try {
                    bridge.stop();
                } catch (Throwable ignored) {
                    // As far as it lets itself be stopped.
                }
                throw halfway;
            }
            bridges.add(bridge);
            running |= toolkit;
            if (bridges.size() > 1) {
                link.tell(Ask.TOOLKITS, new Wire.Out().u8(running));
            }
        } catch (LinkageError unreachable) {
            // Its classes are not where the agent can reach them: asking again would find the same.
            never |= toolkit;
        } catch (Throwable notNow) {
            // Busy, or not there after all: tried again when Auri is quiet.
        }
    }

    synchronized void end() {
        for (Bridge bridge : bridges) {
            try {
                bridge.stop();
            } catch (Throwable ignored) {
                // Ended as far as it can be.
            }
        }
        ended = true;
        bridges.clear();
        running = 0;
        ids.clear();
    }

    @Override
    public void tell(int what, Wire.Out body) {
        link.tell(what, body);
    }

    /** A toolkit may start long after the program: a window of JavaFX in a Swing program. */
    @Override
    public void idle() {
        if (++idles % 2 == 0) {
            int present = Toolkits.present();
            dropGone(present);
            if ((present & ~running) != 0) {
                begin(present);
            }
        }
    }

    /** A toolkit that ended (JavaFX ends with its last window) answers nothing more: its bridge is let go. */
    private synchronized void dropGone(int present) {
        int gone = running & ~present & Agent.FX;
        if (gone == 0 || ended) {
            return;
        }
        for (java.util.Iterator<Bridge> each = bridges.iterator(); each.hasNext();) {
            Bridge bridge = each.next();
            if (bridge.toolkit() == Agent.FX) {
                each.remove();
                try {
                    bridge.stop();
                } catch (Throwable ignored) {
                    // Ended as far as it can be.
                }
            }
        }
        running &= ~gone;
        link.tell(Ask.TOOLKITS, new Wire.Out().u8(running));
    }

    private synchronized List<Bridge> all() {
        return new ArrayList<Bridge>(bridges);
    }

    private Bridge of(Ref ref) throws Link.Gone {
        Object object = ids.get(ref.id);
        if (object == null) {
            throw new Link.Gone();
        }
        for (Bridge bridge : all()) {
            if (bridge.has(object)) {
                return bridge;
            }
        }
        throw new Link.Gone();
    }

    @Override
    public void answer(int what, Wire.In in, Wire.Out out) throws Exception {
        switch (what) {
            case Ask.WINDOWS: {
                Wire.Out listed = new Wire.Out();
                int count = 0;
                for (Bridge bridge : all()) {
                    try {
                        Wire.Out its = new Wire.Out();
                        int n = bridge.windows(its);
                        listed.all(its);
                        count += n;
                    } catch (Link.Busy busy) {
                        spare(busy);
                    }
                }
                out.u16(count).all(listed);
                return;
            }
            case Ask.FOCUS: {
                Ref focus = null;
                for (Bridge bridge : all()) {
                    try {
                        focus = bridge.focus();
                    } catch (Link.Busy busy) {
                        spare(busy);
                    }
                    if (focus != null) {
                        break;
                    }
                }
                out.object(focus);
                return;
            }
            case Ask.ACTIVE_WINDOW: {
                Ref front = null;
                for (Bridge bridge : all()) {
                    try {
                        front = bridge.activeWindow();
                    } catch (Link.Busy busy) {
                        spare(busy);
                    }
                    if (front != null) {
                        break;
                    }
                }
                out.object(front);
                return;
            }
            case Ask.WATCH: {
                int purpose = in.u8();
                Ref ref = in.object();
                Bridge owner = null;
                Link.Gone gone = null;
                if (ref != null && ref.id != 0) {
                    try {
                        owner = of(ref);
                    } catch (Link.Gone e) {
                        // What was followed before for this is followed no more.
                        gone = e;
                    }
                }
                for (Bridge bridge : all()) {
                    try {
                        bridge.watch(purpose, bridge == owner ? ref : null);
                    } catch (Link.Busy busy) {
                        if (bridge == owner) {
                            throw busy;
                        }
                    }
                }
                if (gone != null) {
                    throw gone;
                }
                return;
            }
            default:
                break;
        }
        Ref ref = in.object();
        if (ref == null) {
            throw new Link.Gone();
        }
        if (ref.id == 0) {
            application(what, in, out);
            return;
        }
        of(ref).answer(what, ref, in, out);
    }

    /** One toolkit that is busy does not hide what the other shows: only a program's one toolkit says busy. */
    private void spare(Link.Busy busy) throws Link.Busy {
        if (all().size() < 2) {
            throw busy;
        }
    }

    private List<Ref> windows() throws Exception {
        List<Ref> windows = new ArrayList<Ref>();
        for (Bridge bridge : all()) {
            try {
                windows.addAll(bridge.topLevels());
            } catch (Link.Busy busy) {
                spare(busy);
            }
        }
        return windows;
    }

    /** The program itself: what holds its windows. */
    private void application(int what, Wire.In in, Wire.Out out) throws Exception {
        switch (what) {
            case Ask.SNAPSHOT:
                out.object(Ref.APPLICATION).u8(Kind.APPLICATION).i64(Kind.ENABLED | Kind.VISIBLE | Kind.SHOWING);
                out.text(Toolkits.programName()).u8(0).text("");
                out.u8(0);
                out.u16(0).i32(0).i32(0).i32(windows().size());
                out.object(null).u8(0).text("").text("");
                return;
            case Ask.ANCESTORS:
                out.u16(0);
                return;
            case Ask.CHILDREN: {
                int start = Math.max(0, in.i32());
                int most = Math.max(0, in.i32());
                List<Ref> windows = windows();
                int end = (int) Math.min((long) windows.size(), (long) start + most);
                out.i32(windows.size());
                out.u16(Math.max(0, end - start));
                for (int i = start; i < end; i++) {
                    out.object(windows.get(i));
                }
                return;
            }
            case Ask.PARENT:
                out.object(null);
                return;
            case Ask.INDEX_IN_PARENT:
                out.i32(-1);
                return;
            case Ask.FOCUSED_WITHIN: {
                Ref focus = null;
                for (Bridge bridge : all()) {
                    try {
                        focus = bridge.focus();
                    } catch (Link.Busy busy) {
                        spare(busy);
                    }
                    if (focus != null) {
                        break;
                    }
                }
                out.object(focus);
                return;
            }
            default:
                throw new Link.Unsupported();
        }
    }
}
