// The objects of a JavaFX program as Auri is shown them: as JavaFX shows
// them to the screen readers of other systems. A node that is only there to
// lay others out is passed over and what it holds stands in its place; a
// control is one object, not the shapes it is drawn with; the rows of a list,
// a tree and a table are named by their places.
package auri.java.fx;

import auri.java.Ids;
import auri.java.Link;
import auri.java.Ref;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashSet;
import java.util.List;
import java.util.Set;

import javafx.scene.Node;
import javafx.scene.Parent;
import javafx.scene.Scene;
import javafx.stage.PopupWindow;
import javafx.stage.Window;

final class Tree {
    /** The objects of one that are gone through, at most. */
    static final int MOST_CHILDREN = 2048;
    /** How deep a scene is gone into below one object. */
    private static final int MOST_DEPTH = 64;

    /** Nodes that only lay others out, or are drawn parts of a control. */
    private static final Set<String> PASSED = new HashSet<String>(Arrays.asList("NODE", "PARENT", "TABLE_ROW", "TREE_TABLE_ROW", "THUMB"));
    /** Controls that are one object whatever they are drawn with. */
    private static final Set<String> WHOLE = new HashSet<String>(Arrays.asList(
            "BUTTON", "CHECK_BOX", "RADIO_BUTTON", "TOGGLE_BUTTON", "HYPERLINK", "TEXT", "TEXT_FIELD", "TEXT_AREA", "PASSWORD_FIELD", "SLIDER", "SCROLL_BAR",
            "PROGRESS_INDICATOR", "SPINNER", "COMBO_BOX", "DATE_PICKER", "MENU_BUTTON", "SPLIT_MENU_BUTTON", "TAB_ITEM", "MENU_ITEM", "CHECK_MENU_ITEM",
            "RADIO_MENU_ITEM", "MENU", "TABLE_COLUMN", "IMAGE_VIEW", "TOOLTIP", "LIST_ITEM", "TREE_ITEM", "TABLE_CELL", "TREE_TABLE_CELL", "INCREMENT_BUTTON",
            "DECREMENT_BUTTON", "PAGE_ITEM"));
    private static final Set<String> ROWS = new HashSet<String>(Arrays.asList("LIST_ITEM", "TREE_ITEM", "TABLE_CELL", "TREE_TABLE_CELL", "TABLE_ROW", "TREE_TABLE_ROW"));

    private final Ids ids;

    Tree(Ids ids) {
        this.ids = ids;
    }

    static boolean passed(String role) {
        return PASSED.contains(role);
    }

    /** True for a list, a tree or a table: what shows rows that are named by their places. */
    static boolean holdsRows(String role) {
        return role.equals("LIST_VIEW") || role.equals("TREE_VIEW") || role.equals("TABLE_VIEW") || role.equals("TREE_TABLE_VIEW");
    }

    static boolean isTable(String role) {
        return role.equals("TABLE_VIEW") || role.equals("TREE_TABLE_VIEW");
    }

    Item of(Window window) {
        return new Item(new Ref(ids.of(window)), window);
    }

    Item of(Node node) {
        return new Item(new Ref(ids.of(node)), node);
    }

    /** The row or cell at `index` of a list, tree or table; its node is null while it is not shown and cannot be made. */
    Item part(Node holder, int index) {
        return new Item(new Ref(ids.of(holder)).child(index), holder, index, cell(holder, index));
    }

    Item resolve(Ref ref) throws Link.Gone {
        Object object = ids.get(ref.id);
        if (object instanceof Window && ref.path.length == 0) {
            return of((Window) object);
        }
        if (!(object instanceof Node)) {
            throw new Link.Gone();
        }
        Node node = (Node) object;
        if (node.getScene() == null) {
            throw new Link.Gone();
        }
        if (ref.path.length == 0) {
            return new Item(ref, node);
        }
        if (ref.path.length != 1 || ref.path[0] < 0 || !holdsRows(Attr.role(node))) {
            throw new Link.Gone();
        }
        Item part = part(node, ref.path[0]);
        if (part.node == null) {
            throw new Link.Gone();
        }
        return part;
    }

    // Rows.

    static int rows(Node holder) {
        int rows = Attr.number(holder, "ROW_COUNT", -1);
        if (rows < 0) {
            rows = Attr.number(holder, "ITEM_COUNT", -1);
        }
        if (rows < 0) {
            Object items = Attr.call(holder, "getItems");
            rows = items instanceof List ? ((List<?>) items).size() : Attr.whole(holder, "getExpandedItemCount", 0);
        }
        return Math.max(0, rows);
    }

    static int columns(Node holder) {
        int columns = Attr.number(holder, "COLUMN_COUNT", -1);
        if (columns < 0) {
            Object shown = Attr.call(holder, "getVisibleLeafColumns");
            columns = shown instanceof List ? ((List<?>) shown).size() : 0;
        }
        return Math.max(0, columns);
    }

    /** How many rows or cells a holder has: what its children are counted as. */
    static int parts(Node holder) {
        long rows = rows(holder);
        return (int) Math.min(Integer.MAX_VALUE, isTable(Attr.role(holder)) ? rows * columns(holder) : rows);
    }

    private static Node cell(Node holder, int index) {
        String role = Attr.role(holder);
        Integer at = Integer.valueOf(index);
        if (isTable(role)) {
            int columns = columns(holder);
            if (columns <= 0) {
                return null;
            }
            return Attr.node(holder, "CELL_AT_ROW_COLUMN", Integer.valueOf(index / columns), Integer.valueOf(index % columns));
        }
        Node cell = role.equals("LIST_VIEW") ? Attr.node(holder, "ITEM_AT_INDEX", at) : null;
        return cell != null ? cell : Attr.node(holder, "ROW_AT_INDEX", at);
    }

    /** The list, tree or table a row or cell is of. */
    private static Node holderOf(Node cell) {
        Node up = cell.getParent();
        for (int levels = 0; up != null && levels < MOST_DEPTH; levels++, up = up.getParent()) {
            if (holdsRows(Attr.role(up))) {
                return up;
            }
        }
        return null;
    }

    /** The place of a row or cell in its holder; -1 when it does not say. */
    private static int placeOf(Node holder, Node cell, String role) {
        if (role.equals("TABLE_CELL") || role.equals("TREE_TABLE_CELL")) {
            int row = Attr.number(cell, "ROW_INDEX", -1);
            int column = Attr.number(cell, "COLUMN_INDEX", -1);
            int columns = columns(holder);
            return row < 0 || column < 0 || column >= columns ? -1 : row * columns + column;
        }
        int row = Attr.number(cell, "INDEX", -1);
        if (row < 0) {
            row = Attr.whole(cell, "getIndex", -1);
        }
        return row < 0 ? -1 : (isTable(Attr.role(holder)) ? row * columns(holder) : row);
    }

    /** The object a node is, or is drawn as a part of: the nearest one Auri is shown. Null for one in no window. */
    Item exposed(Node node) {
        Node at = node;
        for (int levels = 0; at != null && levels < MOST_DEPTH; levels++, at = at.getParent()) {
            String role = Attr.role(at);
            if (ROWS.contains(role)) {
                Node holder = holderOf(at);
                int place = holder == null ? -1 : placeOf(holder, at, role);
                if (place >= 0) {
                    return new Item(new Ref(ids.of(holder)).child(place), holder, place, cell(holder, place) == null ? at : cell(holder, place));
                }
            }
            if (!passed(role)) {
                return of(at);
            }
        }
        Scene scene = node.getScene();
        return scene == null || scene.getWindow() == null ? null : of(scene.getWindow());
    }

    // Above and below.

    /** The object above; null for a window of the program itself. */
    Item parent(Item item) {
        if (item.isWindow()) {
            if (item.window instanceof PopupWindow) {
                PopupWindow popup = (PopupWindow) item.window;
                Node opener = popup.getOwnerNode();
                if (opener != null && opener.getScene() != null) {
                    return exposed(opener);
                }
                Window owner = popup.getOwnerWindow();
                return owner == null ? null : of(owner);
            }
            return null;
        }
        if (item.isPart()) {
            return of(item.holder);
        }
        Node up = item.node.getParent();
        for (int levels = 0; up != null && levels < MOST_DEPTH; levels++, up = up.getParent()) {
            String role = Attr.role(up);
            if (ROWS.contains(role)) {
                // A control inside a cell (the box of a cell that is edited).
                Item cell = exposed(up);
                if (cell != null) {
                    return cell;
                }
            }
            if (!passed(role)) {
                return of(up);
            }
        }
        Scene scene = item.node.getScene();
        return scene == null || scene.getWindow() == null ? null : of(scene.getWindow());
    }

    /** The nodes Auri is shown inside an object that is not a holder of rows. */
    List<Node> nodesIn(Item item) {
        List<Node> found = new ArrayList<Node>();
        if (item.isWindow()) {
            Scene scene = item.window.getScene();
            Parent root = scene == null ? null : scene.getRoot();
            if (root != null) {
                if (passed(Attr.role(root))) {
                    gather(root, "", found, 0);
                } else {
                    found.add(root);
                }
            }
            return found;
        }
        if (item.node == null || WHOLE.contains(item.role()) || holdsRows(item.role())) {
            return found;
        }
        if (item.node instanceof Parent) {
            gather((Parent) item.node, Attr.text(item.node, "TEXT"), found, 0);
        }
        return found;
    }

    private static void gather(Parent in, String ownName, List<Node> found, int depth) {
        if (depth > MOST_DEPTH) {
            return;
        }
        List<Node> below;
        try {
            below = new ArrayList<Node>(in.getChildrenUnmodifiable());
        } catch (RuntimeException changing) {
            return;
        }
        for (Node node : below) {
            if (found.size() >= MOST_CHILDREN) {
                return;
            }
            if (node == null || !node.isVisible()) {
                continue;
            }
            String role = Attr.role(node);
            if (passed(role)) {
                if (node instanceof Parent) {
                    gather((Parent) node, ownName, found, depth + 1);
                }
            } else if (role.equals("TEXT")) {
                // The words a control is drawn with are the control's own name, not an object beside it.
                String words = Attr.text(node, "TEXT");
                if (!words.trim().isEmpty() && !words.equals(ownName)) {
                    found.add(node);
                }
            } else if (role.equals("SCROLL_BAR") && !node.isFocusTraversable()) {
                // The bars of what scrolls are parts of it.
                continue;
            } else {
                found.add(node);
            }
        }
    }

    int childCount(Item item) {
        if (!item.isWindow() && item.node != null && !item.isPart() && holdsRows(item.role())) {
            return parts(item.node);
        }
        return nodesIn(item).size();
    }

    List<Ref> children(Item item, int start, int most) {
        List<Ref> children = new ArrayList<Ref>();
        if (start < 0 || most <= 0) {
            return children;
        }
        if (!item.isWindow() && item.node != null && !item.isPart() && holdsRows(item.role())) {
            int count = parts(item.node);
            Ref holder = item.ref;
            for (int i = start; i < count && children.size() < most; i++) {
                children.add(holder.child(i));
            }
            return children;
        }
        List<Node> nodes = nodesIn(item);
        for (int i = start; i < nodes.size() && children.size() < most; i++) {
            children.add(of(nodes.get(i)).ref);
        }
        return children;
    }

    /** The place of an object in the one above it; -1 when it is not found there. */
    int indexInParent(Item item) {
        if (item.isPart()) {
            return item.index;
        }
        Item parent = parent(item);
        if (parent == null || item.isWindow()) {
            return -1;
        }
        List<Node> beside = nodesIn(parent);
        for (int i = 0; i < beside.size(); i++) {
            if (beside.get(i) == item.node) {
                return i;
            }
        }
        return -1;
    }

    /** True when `node` is `above` or inside it. */
    static boolean within(Node node, Node above) {
        Node at = node;
        for (int levels = 0; at != null && levels < 4 * MOST_DEPTH; levels++, at = at.getParent()) {
            if (at == above) {
                return true;
            }
        }
        return false;
    }

    /** The window a node is in. */
    static Window windowOf(Node node) {
        Scene scene = node == null ? null : node.getScene();
        return scene == null ? null : scene.getWindow();
    }
}
