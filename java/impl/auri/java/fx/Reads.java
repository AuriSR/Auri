// What Auri reads of a JavaFX program beyond one object: its windows, the
// menu that is open, the list of suggestions beside a text, the words of a
// dialog, the object at a point.
package auri.java.fx;

import auri.java.Kind;
import auri.java.Ref;
import auri.java.Wire;

import java.awt.Rectangle;
import java.lang.ref.WeakReference;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.WeakHashMap;

import javafx.geometry.Bounds;
import javafx.scene.Node;
import javafx.scene.Parent;
import javafx.scene.Scene;
import javafx.stage.PopupWindow;
import javafx.stage.Stage;
import javafx.stage.Window;

final class Reads {
    /** Objects looked at, at most, for one question that goes through many. */
    private static final int MOST_LOOKED_AT = 4000;
    /** More of the words of a dialog than this are not read. */
    private static final int MOST_WORDS = 8000;
    /** How long the menu bars found in a window are believed, in milliseconds. */
    private static final long BARS_KEPT_MS = 2000;

    private static final class Bars {
        final List<WeakReference<Node>> bars = new ArrayList<WeakReference<Node>>();
        long found;
    }

    private final Fx fx;
    private final Map<Scene, Bars> menuBars = new WeakHashMap<Scene, Bars>();

    Reads(Fx fx) {
        this.fx = fx;
    }

    int windows(Wire.Out out) {
        Window front = fx.follow.front();
        int count = 0;
        for (Window window : fx.shown()) {
            Rectangle area = Geo.onScreen(window);
            if (area == null) {
                continue;
            }
            out.object(fx.tree.of(window).ref);
            out.text(window instanceof Stage ? Words.plain(((Stage) window).getTitle()) : "");
            out.rect(area);
            out.bool(window == front);
            count++;
        }
        return count;
    }

    /** How many windows own `window` up to `above`; -1 when `above` is not among them. */
    private static int depthBelow(Window window, Window above) {
        Window at = window;
        for (int depth = 0; at != null && depth < 32; depth++) {
            if (at == above) {
                return depth;
            }
            at = at instanceof PopupWindow ? ((PopupWindow) at).getOwnerWindow() : at instanceof Stage ? ((Stage) at).getOwner() : null;
        }
        return -1;
    }

    private static boolean inMenu(String role) {
        return role.equals("MENU_ITEM") || role.equals("CHECK_MENU_ITEM") || role.equals("RADIO_MENU_ITEM") || role.equals("MENU");
    }

    /** The nodes of `role` in a scene, nearest the top first; lists, trees and tables are not gone into. */
    private static List<Node> find(Scene scene, String role, int most) {
        List<Node> found = new ArrayList<Node>();
        Parent root = scene == null ? null : scene.getRoot();
        if (root == null) {
            return found;
        }
        ArrayDeque<Node> open = new ArrayDeque<Node>();
        open.add(root);
        int looked = 0;
        while (!open.isEmpty() && looked++ < MOST_LOOKED_AT && found.size() < most) {
            Node node = open.poll();
            String is = Attr.role(node);
            if (is.equals(role)) {
                found.add(node);
                continue;
            }
            if (!(node instanceof Parent) || (Tree.holdsRows(is) && !Tree.holdsRows(role))) {
                continue;
            }
            try {
                for (Node below : ((Parent) node).getChildrenUnmodifiable()) {
                    if (below != null && below.isVisible()) {
                        open.add(below);
                    }
                }
            } catch (RuntimeException changing) {
                // Passed over.
            }
        }
        return found;
    }

    private List<Node> barsOf(Scene scene) {
        Bars kept = menuBars.get(scene);
        long now = System.nanoTime() / 1_000_000;
        if (kept == null || now - kept.found > BARS_KEPT_MS) {
            kept = new Bars();
            kept.found = now;
            for (Node bar : find(scene, "MENU_BAR", 4)) {
                kept.bars.add(new WeakReference<Node>(bar));
            }
            menuBars.put(scene, kept);
        }
        List<Node> bars = new ArrayList<Node>();
        for (WeakReference<Node> one : kept.bars) {
            Node bar = one.get();
            if (bar != null && bar.getScene() == scene) {
                bars.add(bar);
            }
        }
        return bars;
    }

    /** The item the keys are on in the menus that are open over `front`; null while none is open. */
    Node menuChoice(Window front) {
        Node best = null;
        int bestDepth = -1;
        boolean open = false;
        for (Window window : fx.shown()) {
            if (!(window instanceof PopupWindow)) {
                continue;
            }
            int depth = depthBelow(window, front);
            Scene scene = window.getScene();
            if (depth < 0 || scene == null) {
                continue;
            }
            Node owner = scene.getFocusOwner();
            if (owner != null && inMenu(Attr.role(owner))) {
                open = true;
                // A menu that is shown but left for the one that opened it keeps its item: the keyboard says which.
                if (depth > bestDepth && owner.isFocused()) {
                    best = owner;
                    bestDepth = depth;
                }
            }
        }
        if (best != null) {
            return best;
        }
        // A menu of the menu bar that is open, or walked to, with none of its items chosen yet.
        for (Node bar : barsOf(front.getScene())) {
            Node button = Attr.node(bar, "FOCUS_NODE");
            if (button != null && button.getScene() != null && Kinds.shown(button) && (open || button != bar)) {
                return button;
            }
        }
        return null;
    }

    /** The item chosen in a list of suggestions shown beside the text field `item`; null for none. */
    Ref suggested(Item item) {
        if (item.node == null || !(item.role().equals("TEXT_FIELD") || item.role().equals("TEXT_AREA"))) {
            return null;
        }
        Window home = Tree.windowOf(item.node);
        if (home == null) {
            return null;
        }
        for (Window window : fx.shown()) {
            if (!(window instanceof PopupWindow) || depthBelow(window, home) < 0 || window.getClass().getName().endsWith(".Tooltip")) {
                continue;
            }
            for (Node list : find(window.getScene(), "LIST_VIEW", 1)) {
                int chosen = Attr.whole(Attr.call(list, "getSelectionModel"), "getSelectedIndex", -1);
                if (chosen >= 0 && chosen < Tree.rows(list)) {
                    return fx.tree.of(list).ref.child(chosen);
                }
            }
        }
        return null;
    }

    /** The first object of `kind` inside `root` that is on the screen, breadth first. */
    Ref findRole(Item root, int kind) {
        ArrayDeque<Item> open = new ArrayDeque<Item>();
        open.add(root);
        int looked = 0;
        while (!open.isEmpty() && looked++ < MOST_LOOKED_AT) {
            Item item = open.poll();
            int found = fx.kind(item);
            if (item != root && found == kind && (item.isWindow() || item.node == null || Kinds.shown(item.node))) {
                return item.ref;
            }
            // What a list, a tree or a table holds is not gone through: it may be very much.
            if (found == Kind.LIST || found == Kind.TREE || found == Kind.TABLE) {
                continue;
            }
            for (Node below : fx.tree.nodesIn(item)) {
                open.add(fx.tree.of(below));
            }
        }
        return null;
    }

    /** The words shown inside a node that are no control's own: labels and texts. */
    private void words(Node in, StringBuilder text, boolean labels, int depth) {
        if (depth > 64 || text.length() > MOST_WORDS || in == null || !in.isVisible()) {
            return;
        }
        String role = Attr.role(in);
        if (role.equals("TEXT")) {
            // A label that names a control is read with it.
            if (!labels && Attr.call(in, "getLabelFor") != null) {
                return;
            }
            String words = Words.plain(Attr.text(in, "TEXT"));
            if (!words.isEmpty()) {
                if (text.length() > 0) {
                    text.append(text.charAt(text.length() - 1) == '.' ? " " : "\n");
                }
                text.append(words);
            }
            return;
        }
        if (!Tree.passed(role) && !role.equals("DIALOG") && !role.equals("SCROLL_PANE") && !role.equals(Attr.OWN)) {
            return;
        }
        if (in instanceof Parent) {
            try {
                for (Node below : new ArrayList<Node>(((Parent) in).getChildrenUnmodifiable())) {
                    words(below, text, labels, depth + 1);
                }
            } catch (RuntimeException changing) {
                // Read as far as it was.
            }
        }
    }

    /** What an object shows inside itself, as one text. */
    String contentText(Item item) {
        StringBuilder text = new StringBuilder();
        if (item.isWindow()) {
            Scene scene = item.window.getScene();
            words(scene == null ? null : scene.getRoot(), text, true, 0);
        } else if (item.node instanceof Parent && !Tree.holdsRows(item.role()) && fx.kind(item) != Kind.LABEL) {
            try {
                for (Node below : new ArrayList<Node>(((Parent) item.node).getChildrenUnmodifiable())) {
                    words(below, text, true, 0);
                }
            } catch (RuntimeException changing) {
                // Read as far as it was.
            }
        }
        if (text.length() == 0 && !item.isWindow()) {
            int[] source = {0};
            return Words.name(item, fx.kind(item), source);
        }
        return text.toString();
    }

    /** What a dialog says: its heading and its message, not the labels of its fields. */
    String dialogText(Item item) {
        Window window = item.isWindow() ? item.window : Tree.windowOf(item.node);
        Scene scene = window == null ? null : window.getScene();
        Parent root = scene == null ? null : scene.getRoot();
        if (root == null) {
            return "";
        }
        StringBuilder text = new StringBuilder();
        // The pane of JavaFX's own dialogs says its heading and its message itself.
        String heading = Words.plain(Attr.string(root, "getHeaderText"));
        String message = Words.plain(Attr.string(root, "getContentText"));
        if (!heading.isEmpty() || !message.isEmpty()) {
            text.append(heading);
            if (!heading.isEmpty() && !message.isEmpty()) {
                text.append('\n');
            }
            return text.append(message).toString();
        }
        words(root, text, false, 0);
        return text.toString();
    }

    private static boolean holds(Node node, double x, double y) {
        Bounds area = Geo.bounds(node);
        return area != null && x >= area.getMinX() && x < area.getMaxX() && y >= area.getMinY() && y < area.getMaxY();
    }

    /** The row or cell under a point of a list, tree or table. */
    private Item rowAt(Node holder, double x, double y) {
        Node at = holder;
        for (int depth = 0; depth < 64 && at instanceof Parent; depth++) {
            Node next = null;
            try {
                List<Node> below = ((Parent) at).getChildrenUnmodifiable();
                for (int i = below.size() - 1; i >= 0; i--) {
                    Node node = below.get(i);
                    if (node != null && node.isVisible() && holds(node, x, y)) {
                        next = node;
                        break;
                    }
                }
            } catch (RuntimeException changing) {
                return null;
            }
            if (next == null) {
                return null;
            }
            String role = Attr.role(next);
            if (role.equals("LIST_ITEM") || role.equals("TREE_ITEM") || role.equals("TABLE_CELL") || role.equals("TREE_TABLE_CELL") || role.equals("CHECK_BOX_TREE_ITEM")) {
                Item row = fx.tree.exposed(next);
                return row != null && row.isPart() ? row : null;
            }
            at = next;
        }
        return null;
    }

    /** The innermost object at a point of the window of `root`, in pixels of that window; null for none. */
    Ref objectAt(Item root, int x, int y) {
        Window window = root.isWindow() ? root.window : Tree.windowOf(root.node);
        if (window == null) {
            return null;
        }
        double[] at = Geo.toScreen(window, x, y);
        Item item = root;
        if (!root.isWindow() && (root.node == null || !holds(root.node, at[0], at[1]))) {
            return null;
        }
        for (int depth = 0; depth < 128; depth++) {
            if (!item.isWindow() && !item.isPart() && Tree.holdsRows(item.role())) {
                Item row = rowAt(item.node, at[0], at[1]);
                return row == null ? item.ref : row.ref;
            }
            List<Node> below = fx.tree.nodesIn(item);
            Node next = null;
            // What is drawn last lies on top.
            for (int i = below.size() - 1; i >= 0; i--) {
                if (holds(below.get(i), at[0], at[1])) {
                    next = below.get(i);
                    break;
                }
            }
            if (next == null) {
                break;
            }
            item = fx.tree.of(next);
        }
        return item == root && root.isWindow() ? root.ref : item.ref;
    }
}
