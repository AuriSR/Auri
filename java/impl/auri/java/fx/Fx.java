// JavaFX programs, read for Auri. JavaFX tells screen readers what its
// controls are on Windows and macOS and has nothing of the kind on Linux;
// but every node of a scene answers the same questions those are asked, to
// whoever asks. The agent asks them, on JavaFX's own thread, where alone a
// scene may be touched, and none waits there for long (Edt).
package auri.java.fx;

import auri.java.Ask;
import auri.java.Bridge;
import auri.java.Edt;
import auri.java.Ids;
import auri.java.Kind;
import auri.java.Link;
import auri.java.Ref;
import auri.java.Wire;

import java.awt.Rectangle;
import java.lang.reflect.Method;
import java.util.ArrayList;
import java.util.Iterator;
import java.util.List;
import java.util.concurrent.Callable;

import javafx.application.Platform;
import javafx.scene.Node;
import javafx.scene.Scene;
import javafx.stage.PopupWindow;
import javafx.stage.Window;

public final class Fx implements Bridge {
    /** Objects above one, at most, that are told. */
    private static final int MOST_ANCESTORS = 48;
    /** The objects inside one that are listed at once. */
    private static final int MOST_LISTED = 512;

    private static final Edt.Poster POSTER = new Edt.Poster() {
        @Override
        public void post(Runnable work) {
            Platform.runLater(work);
        }
    };

    final Tree tree;
    final Follow follow = new Follow(this);
    final Reads reads = new Reads(this);
    private final Shot shot = new Shot(this);
    private final Edt edt = new Edt(POSTER);
    private final Teller teller;
    private final Method allWindows = windowsMethod();

    public Fx(Ids ids, Teller teller) {
        this.tree = new Tree(ids);
        this.teller = teller;
    }

    void tell(int what, Wire.Out body) {
        teller.tell(what, body);
    }

    /** Every window JavaFX has: asked by the name newer JavaFX gives it, else by the older one. */
    private static Method windowsMethod() {
        for (String name : new String[] {"getWindows", "impl_getWindows"}) {
            try {
                return Window.class.getMethod(name);
            } catch (NoSuchMethodException | RuntimeException other) {
                // The other name.
            }
        }
        return null;
    }

    /** The windows on the screen. On JavaFX's thread. */
    List<Window> shown() {
        List<Window> shown = new ArrayList<Window>();
        if (allWindows == null) {
            return shown;
        }
        try {
            Object all = allWindows.invoke(null);
            Iterator<?> each = all instanceof Iterable ? ((Iterable<?>) all).iterator() : all instanceof Iterator ? (Iterator<?>) all : null;
            while (each != null && each.hasNext()) {
                Object window = each.next();
                if (window instanceof Window && ((Window) window).isShowing()) {
                    shown.add((Window) window);
                }
            }
        } catch (Exception | LinkageError unknown) {
            // None known.
        }
        return shown;
    }

    /** What an object is. The pane of a menu opened from a menu is passed over: the menu was told already. */
    int kind(Item item) {
        int kind = Kinds.of(item);
        if (kind == Kind.MENU && !item.isWindow() && item.role().equals("CONTEXT_MENU")) {
            Window window = Tree.windowOf(item.node);
            Node opener = window instanceof PopupWindow ? ((PopupWindow) window).getOwnerNode() : null;
            if (opener != null) {
                String by = Attr.role(opener);
                if (by.equals("MENU") || by.equals("MENU_ITEM") || by.equals("MENU_BUTTON") || by.equals("SPLIT_MENU_BUTTON")) {
                    return Kind.FILLER;
                }
            }
        }
        return kind;
    }

    /** The row the user is on in a list, a tree or a table, or the tab chosen in a tab pane; null for any other. */
    Ref active(Item item) {
        if (item == null || item.isWindow() || item.node == null || item.isPart()) {
            return null;
        }
        String role = item.role();
        Node node = item.node;
        if (role.equals("TAB_PANE")) {
            Node tab = Attr.node(node, "FOCUS_ITEM");
            return tab == null || tab.getScene() == null ? null : tree.of(tab).ref;
        }
        if (!Tree.holdsRows(role)) {
            return null;
        }
        Object focus = Attr.call(node, "getFocusModel");
        int row = Attr.whole(focus, "getFocusedIndex", -1);
        if (row < 0) {
            row = Attr.whole(Attr.call(node, "getSelectionModel"), "getSelectedIndex", -1);
        }
        if (row < 0 || row >= Tree.rows(node)) {
            return null;
        }
        if (!Tree.isTable(role)) {
            return item.ref.child(row);
        }
        int columns = Tree.columns(node);
        if (columns <= 0) {
            return null;
        }
        // Where rows are chosen whole, no column is the user's: the row is read from its first.
        int column = Attr.whole(Attr.call(focus, "getFocusedCell"), "getColumn", -1);
        long place = (long) row * columns + (column < 0 || column >= columns ? 0 : column);
        return place > Integer.MAX_VALUE ? null : item.ref.child((int) place);
    }

    @Override
    public int toolkit() {
        return auri.java.Agent.FX;
    }

    @Override
    public boolean has(Object object) {
        return object instanceof Node || object instanceof Window;
    }

    @Override
    public void start() throws Exception {
        edt.call(new Callable<Void>() {
            @Override
            public Void call() {
                follow.install();
                return null;
            }
        });
    }

    @Override
    public void stop() {
        follow.halt();
        try {
            Platform.runLater(new Runnable() {
                @Override
                public void run() {
                    try {
                        follow.remove();
                    } catch (RuntimeException | LinkageError | AssertionError ignored) {
                        // Taken off as far as it lets itself be.
                    }
                }
            });
        } catch (RuntimeException ended) {
            // JavaFX has ended, and what followed it with it.
        }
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
                follow.ask(purpose, ref == null ? null : tree.resolve(ref));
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
                for (Window window : shown()) {
                    shown.add(tree.of(window).ref);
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
                Window front = follow.front();
                Item target = front == null ? null : follow.target(front);
                return target == null ? null : target.ref;
            }
        });
    }

    @Override
    public Ref activeWindow() throws Exception {
        return edt.call(new Callable<Ref>() {
            @Override
            public Ref call() {
                Window front = follow.front();
                return front == null ? null : tree.of(front).ref;
            }
        });
    }

    private void answerNow(int what, Ref ref, Wire.In in, Wire.Out out) throws Exception {
        Item item = tree.resolve(ref);
        switch (what) {
            case Ask.SNAPSHOT:
                shot.write(item, out);
                break;
            case Ask.ANCESTORS: {
                List<Item> above = new ArrayList<Item>();
                for (Item up = tree.parent(item); up != null && above.size() < MOST_ANCESTORS; up = tree.parent(up)) {
                    above.add(up);
                }
                out.u16(above.size());
                for (Item up : above) {
                    shot.write(up, out);
                }
                break;
            }
            case Ask.CHILDREN: {
                int start = in.i32();
                int most = Math.max(0, Math.min(in.i32(), MOST_LISTED));
                List<Ref> children = tree.children(item, start, most);
                out.i32(tree.childCount(item));
                out.u16(children.size());
                for (Ref child : children) {
                    out.object(child);
                }
                break;
            }
            case Ask.OUTLINE:
                shot.outline(item, Math.max(0, Math.min(in.i32(), MOST_LISTED)), out);
                break;
            case Ask.FOCUSED_WITHIN: {
                Window front = follow.front();
                Item target = front == null ? null : follow.target(front);
                boolean inside = target != null && (item.isWindow() ? Tree.windowOf(nodeOf(target)) == item.window || target.window == item.window
                        : item.node != null && nodeOf(target) != null && Tree.within(nodeOf(target), item.isPart() ? item.holder : item.node));
                out.object(inside ? target.ref : null);
                break;
            }
            case Ask.FIND_ROLE:
                out.object(reads.findRole(item, in.u8()));
                break;
            case Ask.CONTENT_TEXT:
                out.text(reads.contentText(item));
                break;
            case Ask.DIALOG_TEXT:
                out.text(reads.dialogText(item));
                break;
            case Ask.TEXT_STATE:
                Texts.state(item, out);
                break;
            case Ask.TEXT_UNIT: {
                int offset = in.i32();
                int[] span = Texts.unit(item, offset, in.u8() == 0);
                out.i32(span[0]).i32(span[1]).text(Texts.range(item, span[0], span[1]));
                break;
            }
            case Ask.TEXT_RANGE: {
                int start = in.i32();
                out.text(Texts.range(item, start, in.i32()));
                break;
            }
            case Ask.SET_CARET:
                Texts.setCaret(item, in.i32());
                break;
            case Ask.INSERT_TEXT: {
                int offset = in.i32();
                out.bool(Texts.insert(item, offset, in.text()));
                break;
            }
            case Ask.CHARACTER_EXTENTS:
                out.rect(Texts.characterArea(item, in.i32()));
                break;
            case Ask.RANGE_EXTENTS: {
                int start = in.i32();
                out.rect(Texts.rangeArea(item, start, in.i32()));
                break;
            }
            case Ask.OFFSET_AT_POINT: {
                int x = in.i32();
                out.i32(Texts.offsetAt(item, x, in.i32()));
                break;
            }
            case Ask.TEXT_FORMAT:
                in.i32();
                Texts.format(item, out);
                break;
            case Ask.ACTIVATE:
                out.bool(Acts.activate(item, kind(item)));
                break;
            case Ask.GRAB_FOCUS:
                out.bool(Acts.grabFocus(item));
                break;
            case Ask.CONTEXT_MENU:
                out.bool(Acts.contextMenu(item));
                break;
            case Ask.SCROLL_INTO_VIEW:
                Acts.scrollIntoView(item);
                break;
            case Ask.SELECTED_CHILD:
            case Ask.SELECTED_ROW:
                out.object(active(item));
                break;
            case Ask.SELECTION_COUNT: {
                Object chosen = item.node == null ? null : Attr.call(Attr.call(item.node, "getSelectionModel"), "getSelectedIndices");
                out.i32(chosen instanceof List ? ((List<?>) chosen).size() : 0);
                break;
            }
            case Ask.CELL_OF:
                cellOf(item, out);
                break;
            case Ask.CELL_AT: {
                int row = in.i32();
                int column = in.i32();
                if (item.node == null || item.isPart() || !Tree.isTable(item.role())) {
                    throw new Link.Unsupported();
                }
                int columns = Tree.columns(item.node);
                boolean there = row >= 0 && column >= 0 && column < columns && row < Tree.rows(item.node) && (long) row * columns + column <= Integer.MAX_VALUE;
                out.object(there ? item.ref.child(row * columns + column) : null);
                break;
            }
            case Ask.TABLE_SIZE:
                if (item.node == null || item.isPart() || !Tree.isTable(item.role())) {
                    throw new Link.Unsupported();
                }
                out.i32(Tree.rows(item.node)).i32(Tree.columns(item.node));
                break;
            case Ask.LOCATION: {
                Rectangle area = Geo.inWindow(item);
                out.bool(area != null).rect(area);
                break;
            }
            case Ask.OBJECT_AT: {
                int x = in.i32();
                out.object(reads.objectAt(item, x, in.i32()));
                break;
            }
            case Ask.SCREEN_OFFSET: {
                Window window = item.isWindow() ? item.window : Tree.windowOf(item.node);
                Rectangle area = window == null ? null : Geo.onScreen(window);
                out.bool(area != null).i32(area == null ? 0 : area.x).i32(area == null ? 0 : area.y);
                break;
            }
            case Ask.INDEX_IN_PARENT:
                out.i32(tree.indexInParent(item));
                break;
            case Ask.PARENT: {
                Item parent = tree.parent(item);
                out.object(parent == null ? (item.isWindow() ? Ref.APPLICATION : null) : parent.ref);
                break;
            }
            default:
                throw new Link.Unsupported();
        }
    }

    private static Node nodeOf(Item item) {
        return item.isPart() ? item.holder : item.node;
    }

    /** Where a cell is in its table, and the heading of its column: a byte for whether it is a cell, then that. */
    private void cellOf(Item item, Wire.Out out) {
        if (!item.isPart() || !Tree.isTable(Attr.role(item.holder))) {
            out.bool(false);
            return;
        }
        int columns = Tree.columns(item.holder);
        if (columns <= 0) {
            out.bool(false);
            return;
        }
        int row = item.index / columns;
        int column = item.index % columns;
        Node heading = Attr.node(item.holder, "COLUMN_AT_INDEX", Integer.valueOf(column));
        out.bool(true);
        out.object(item.ref).object(tree.of(item.holder).ref);
        out.i32(row).i32(column).i32(1).i32(1);
        out.text("").text(heading == null ? "" : Words.plain(Attr.text(heading, "TEXT")));
    }

    /** The scene a node is in, when it is in a window that is shown. */
    static Scene sceneOf(Node node) {
        Scene scene = node.getScene();
        return scene == null || scene.getWindow() == null || !scene.getWindow().isShowing() ? null : scene;
    }
}
