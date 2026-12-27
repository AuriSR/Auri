// What Auri does to an object of a JavaFX program for the user: press it,
// put the keyboard on it, open its menu, bring it into view. Each is done
// after the question is answered: a button may open a window that keeps
// JavaFX's thread until it is closed.
package auri.java.fx;

import auri.java.Kind;

import javafx.application.Platform;
import javafx.scene.Node;

final class Acts {
    private Acts() {
    }

    private static void later(final Runnable work) {
        Platform.runLater(new Runnable() {
            @Override
            public void run() {
                try {
                    work.run();
                } catch (RuntimeException failed) {
                    // The program's own failure.
                }
            }
        });
    }

    private static boolean usable(Item item) {
        return item.node != null && !item.node.isDisabled() && Kinds.shown(item.node);
    }

    /** Make a row the one the user is on in its list, tree or table. */
    private static boolean choose(Item item) {
        if (!item.isPart()) {
            return false;
        }
        Node holder = item.holder;
        boolean table = Tree.isTable(Attr.role(holder));
        int columns = table ? Tree.columns(holder) : 1;
        if (columns <= 0) {
            return false;
        }
        int row = item.index / columns;
        Object selection = Attr.call(holder, "getSelectionModel");
        Object focus = Attr.call(holder, "getFocusModel");
        // A cell of a table whose cells are chosen one by one: the cell, not the first of its row.
        Object column = table && Boolean.TRUE.equals(Attr.call(selection, "isCellSelectionEnabled")) ? Attr.callWith1(holder, "getVisibleLeafColumn", item.index % columns) : null;
        if (column != null && Attr.callWith2(selection, "clearAndSelect", row, column)) {
            Attr.callWith2(focus, "focus", row, column);
            Attr.callWith(holder, "scrollTo", row);
            return true;
        }
        boolean chosen = Attr.callWith(selection, "clearAndSelect", row);
        chosen |= Attr.callWith(focus, "focus", row);
        Attr.callWith(holder, "scrollTo", row);
        return chosen;
    }

    static boolean activate(final Item item, final int kind) {
        if (!usable(item)) {
            return false;
        }
        final Node node = item.node;
        later(new Runnable() {
            @Override
            public void run() {
                boolean row = kind == Kind.TREE_ITEM || item.role().equals("TREE_TABLE_CELL");
                if (row || (kind == Kind.TOGGLE_BUTTON && item.role().equals("TITLED_PANE")) || kind == Kind.COMBO_BOX) {
                    Node opens = Kinds.opener(node, item.role());
                    Boolean open = Attr.flag(opens, "EXPANDED");
                    // A leaf opens nothing: it is acted on as any row is.
                    if (open != null && !(row && !Boolean.FALSE.equals(Attr.flag(opens, "LEAF")))) {
                        choose(item);
                        Attr.act(opens, open.booleanValue() ? "COLLAPSE" : "EXPAND");
                        return;
                    }
                }
                if (item.isPart()) {
                    choose(item);
                    Node box = Kinds.boxIn(node);
                    if (box != null && !box.isDisabled()) {
                        Attr.act(box, "FIRE");
                    }
                    return;
                }
                if (kind == Kind.TAB) {
                    Attr.act(node, "REQUEST_FOCUS");
                    return;
                }
                Attr.act(node, "FIRE");
            }
        });
        return true;
    }

    static boolean grabFocus(final Item item) {
        if (!usable(item)) {
            return false;
        }
        if (item.isPart()) {
            if (item.holder.isDisabled()) {
                return false;
            }
            later(new Runnable() {
                @Override
                public void run() {
                    choose(item);
                    item.holder.requestFocus();
                }
            });
            return true;
        }
        final Node node = item.node;
        if (!node.isFocusTraversable() && !Attr.role(node).equals("TAB_ITEM")) {
            return false;
        }
        later(new Runnable() {
            @Override
            public void run() {
                Attr.act(node, "REQUEST_FOCUS");
                if (!Attr.role(node).equals("TAB_ITEM") && !node.isFocused()) {
                    node.requestFocus();
                }
            }
        });
        return true;
    }

    static boolean contextMenu(final Item item) {
        if (!usable(item)) {
            return false;
        }
        // The menu of a row is the one of what shows it, or of its list.
        Node asked = item.node;
        if (Attr.call(asked, "getContextMenu") == null && item.isPart()) {
            asked = item.holder;
        }
        // A control shows a menu of its own making where the program gave it none (a text: cut, copy, paste).
        if (!Attr.has(asked, "getContextMenu")) {
            return false;
        }
        final Node target = asked;
        later(new Runnable() {
            @Override
            public void run() {
                Attr.act(target, "SHOW_MENU");
            }
        });
        return true;
    }

    static void scrollIntoView(final Item item) {
        if (item.node == null) {
            return;
        }
        if (item.isPart()) {
            Node holder = item.holder;
            int columns = Tree.isTable(Attr.role(holder)) ? Tree.columns(holder) : 1;
            if (columns > 0) {
                Attr.callWith(holder, "scrollTo", item.index / columns);
            }
            return;
        }
        // The pane that scrolls it, when it is in one.
        Node up = item.node.getParent();
        for (int levels = 0; up != null && levels < 64; levels++, up = up.getParent()) {
            if (Attr.role(up).equals("SCROLL_PANE")) {
                Attr.act(up, "SHOW_ITEM", item.node);
                return;
            }
        }
    }
}
