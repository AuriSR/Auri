// Swing and AWT programs, read for Auri through the Java Accessibility API
// and through Swing itself where that API says too little. Every question is
// answered on Swing's own thread, where alone its components may be touched,
// and none waits there for long (Edt).
package auri.java.swing;

import auri.java.Ask;
import auri.java.Bridge;
import auri.java.Edt;
import auri.java.Ids;
import auri.java.Kind;
import auri.java.Link;
import auri.java.Ref;
import auri.java.Wire;

import java.awt.Component;
import java.awt.KeyboardFocusManager;
import java.awt.Point;
import java.awt.Rectangle;
import java.awt.Window;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.Callable;

import javax.swing.JTabbedPane;
import javax.swing.SwingUtilities;

public final class Swing implements Bridge {
    /** Objects above one, at most, that are told. */
    private static final int MOST_ANCESTORS = 48;
    /** The objects inside one that are listed at once. */
    private static final int MOST_LISTED = 512;

    final Nodes nodes;
    final Items items;
    final Watch watch = new Watch(this);
    final Popups popups = new Popups(this);
    final Progress progress = new Progress(this);
    private final Snap snap;
    final Reads reads = new Reads(this);
    private final Tables tables;
    private final Edt edt = new Edt(Edt.SWING);
    private final Teller teller;

    public Swing(Ids ids, Teller teller) {
        this.nodes = new Nodes(ids);
        this.items = new Items(nodes);
        this.snap = new Snap(this);
        this.tables = new Tables(nodes);
        this.teller = teller;
    }

    void tell(int what, Wire.Out body) {
        teller.tell(what, body);
    }

    @Override
    public int toolkit() {
        return auri.java.Agent.SWING;
    }

    @Override
    public boolean has(Object object) {
        return object instanceof Component;
    }

    @Override
    public void start() throws Exception {
        edt.call(new Callable<Void>() {
            @Override
            public Void call() {
                Ide.readAloud();
                watch.install();
                popups.install();
                for (java.awt.Window open : java.awt.Window.getWindows()) {
                    progress.opened(open);
                }
                return null;
            }
        });
    }

    @Override
    public void stop() {
        Edt.SWING.post(new Runnable() {
            @Override
            public void run() {
                popups.remove();
                progress.remove();
                watch.remove();
            }
        });
    }

    /**
     * The states of an object. A part of a component (the item of a list, a cell) has the keyboard when its
     * component has it and the part is the one the user is on: Swing says that of some parts and not of others.
     */
    long states(Node node, int role) {
        long bits = Roles.states(node, role);
        if (!node.whole()) {
            boolean on = false;
            try {
                on = node.owner.isFocusOwner() && node.ref.equals(items.active(nodes.of(node.owner)));
            } catch (RuntimeException ignored) {
                // Not the one.
            }
            bits = on ? bits | Kind.FOCUSED | Kind.FOCUSABLE : bits & ~Kind.FOCUSED;
        }
        return bits;
    }

    /** The object the user is on when the keyboard is on `owner`. */
    Ref focusTarget(Node owner) {
        Node node = owner;
        // A component that offers nothing: the nearest one above it that does.
        for (int levels = 0; node != null && node.context == null && levels < MOST_ANCESTORS; levels++) {
            node = nodes.parent(node);
        }
        if (node == null) {
            return null;
        }
        // The keyboard is on a tabbed pane for the tab that is chosen in it.
        if (node.component() instanceof JTabbedPane) {
            Ref tab = items.active(node);
            if (tab != null) {
                return tab;
            }
        }
        return node.ref;
    }

    @Override
    public void answer(final int what, final Ref ref, final Wire.In in, final Wire.Out out) throws Exception {
        edt.call(new Callable<Void>() {
            @Override
            public Void call() throws Exception {
                answerNow(what, ref, in, out);
                return null;
            }
        });
    }

    @Override
    public int windows(final Wire.Out out) throws Exception {
        return edt.call(new Callable<Integer>() {
            @Override
            public Integer call() {
                return reads.windows(out);
            }
        });
    }

    @Override
    public void watch(final int purpose, final Ref ref) throws Exception {
        edt.call(new Callable<Void>() {
            @Override
            public Void call() throws Exception {
                watch.ask(purpose, ref == null ? null : nodes.resolve(ref));
                return null;
            }
        });
    }

    @Override
    public List<Ref> topLevels() throws Exception {
        return edt.call(new Callable<List<Ref>>() {
            @Override
            public List<Ref> call() {
                List<Ref> shown = new ArrayList<Ref>();
                for (Window window : Window.getWindows()) {
                    if (window.isShowing()) {
                        shown.add(nodes.of(window).ref);
                    }
                }
                return shown;
            }
        });
    }

    @Override
    public Ref focus() throws Exception {
        return edt.call(new Callable<Ref>() {
            @Override
            public Ref call() {
                return watch.focus();
            }
        });
    }

    @Override
    public Ref activeWindow() throws Exception {
        return edt.call(new Callable<Ref>() {
            @Override
            public Ref call() {
                Window front = watch.front();
                return front == null ? null : nodes.of(front).ref;
            }
        });
    }

    private void answerNow(int what, Ref ref, Wire.In in, Wire.Out out) throws Exception {
        Node node = nodes.resolve(ref);
        switch (what) {
            case Ask.SNAPSHOT:
                snap.write(node, out);
                break;
            case Ask.ANCESTORS: {
                List<Node> above = new ArrayList<Node>();
                for (Node up = nodes.parent(node); up != null && above.size() < MOST_ANCESTORS; up = nodes.parent(up)) {
                    above.add(up);
                }
                out.u16(above.size());
                for (Node up : above) {
                    snap.write(up, out);
                }
                break;
            }
            case Ask.CHILDREN: {
                int start = in.i32();
                int most = Math.max(0, Math.min(in.i32(), MOST_LISTED));
                List<Ref> children = nodes.children(node, start, most);
                out.i32(nodes.childCount(node));
                out.u16(children.size());
                for (Ref child : children) {
                    out.object(child);
                }
                break;
            }
            case Ask.OUTLINE:
                reads.outline(node, Math.max(0, Math.min(in.i32(), MOST_LISTED)), out);
                break;
            case Ask.FOCUSED_WITHIN: {
                Component owner = KeyboardFocusManager.getCurrentKeyboardFocusManager().getFocusOwner();
                Ref focus = owner != null && (owner == node.owner || SwingUtilities.isDescendingFrom(owner, node.owner)) ? focusTarget(nodes.of(owner)) : null;
                out.object(focus);
                break;
            }
            case Ask.FIND_ROLE:
                out.object(reads.findRole(node, in.u8()));
                break;
            case Ask.CONTENT_TEXT:
                out.text(reads.contentText(node));
                break;
            case Ask.DIALOG_TEXT:
                out.text(reads.dialogText(node));
                break;
            case Ask.TEXT_STATE:
                Texts.state(node, out);
                break;
            case Ask.TEXT_UNIT: {
                int offset = in.i32();
                int[] span = Texts.unit(node, offset, in.u8() == 0);
                out.i32(span[0]).i32(span[1]).text(Texts.range(node, span[0], span[1]));
                break;
            }
            case Ask.TEXT_RANGE: {
                int start = in.i32();
                out.text(Texts.range(node, start, in.i32()));
                break;
            }
            case Ask.SET_CARET:
                Texts.setCaret(node, in.i32());
                break;
            case Ask.INSERT_TEXT: {
                int offset = in.i32();
                out.bool(Texts.insert(node, offset, in.text()));
                break;
            }
            case Ask.CHARACTER_EXTENTS:
                out.rect(Texts.characterArea(node, in.i32()));
                break;
            case Ask.RANGE_EXTENTS: {
                int start = in.i32();
                out.rect(Texts.rangeArea(node, start, in.i32()));
                break;
            }
            case Ask.OFFSET_AT_POINT: {
                int x = in.i32();
                out.i32(Texts.offsetAt(node, x, in.i32()));
                break;
            }
            case Ask.TEXT_FORMAT:
                Formats.write(node, in.i32(), out);
                break;
            case Ask.ACTIVATE:
                out.bool(Acts.activate(node));
                break;
            case Ask.GRAB_FOCUS:
                out.bool(Acts.grabFocus(node));
                break;
            case Ask.CONTEXT_MENU:
                out.bool(Acts.contextMenu(node));
                break;
            case Ask.SCROLL_INTO_VIEW:
                Acts.scrollIntoView(node);
                break;
            case Ask.SELECTED_CHILD:
            case Ask.SELECTED_ROW:
                out.object(items.active(node));
                break;
            case Ask.SELECTION_COUNT:
                out.i32(items.selectionCount(node));
                break;
            case Ask.CELL_OF:
                tables.cellOf(node, out);
                break;
            case Ask.CELL_AT: {
                int row = in.i32();
                out.object(tables.cellAt(node, row, in.i32()));
                break;
            }
            case Ask.TABLE_SIZE:
                tables.size(node, out);
                break;
            case Ask.LOCATION: {
                Rectangle area = Geometry.inWindow(node);
                out.bool(area != null).rect(area);
                break;
            }
            case Ask.OBJECT_AT: {
                int x = in.i32();
                out.object(reads.objectAt(node, x, in.i32()));
                break;
            }
            case Ask.SCREEN_OFFSET: {
                Point at = Geometry.windowOnScreen(node.owner);
                out.bool(at != null).i32(at == null ? 0 : at.x).i32(at == null ? 0 : at.y);
                break;
            }
            case Ask.INDEX_IN_PARENT:
                out.i32(nodes.indexInParent(node));
                break;
            case Ask.PARENT: {
                Node parent = nodes.parent(node);
                out.object(parent == null ? (node.component() instanceof Window ? Ref.APPLICATION : null) : parent.ref);
                break;
            }
            default:
                throw new Link.Unsupported();
        }
    }
}
