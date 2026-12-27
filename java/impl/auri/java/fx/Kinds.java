// What an object of a JavaFX program is and the states it is in, as Auri is
// told them.
package auri.java.fx;

import auri.java.Kind;

import java.util.HashMap;
import java.util.Map;

import javafx.scene.Node;
import javafx.scene.Parent;
import javafx.scene.Scene;
import javafx.stage.PopupWindow;
import javafx.stage.Stage;
import javafx.stage.Window;

final class Kinds {
    private Kinds() {
    }

    private static final Map<String, Integer> ROLES = new HashMap<String, Integer>();

    private static void know(String role, int kind) {
        ROLES.put(role, Integer.valueOf(kind));
    }

    static {
        know("BUTTON", Kind.BUTTON);
        know("CHECK_BOX", Kind.CHECK_BOX);
        know("CHECK_BOX_TREE_ITEM", Kind.TREE_ITEM);
        know("CHECK_MENU_ITEM", Kind.CHECK_MENU_ITEM);
        know("COMBO_BOX", Kind.COMBO_BOX);
        know("CONTEXT_MENU", Kind.MENU);
        know("DATE_PICKER", Kind.COMBO_BOX);
        know("DECREMENT_BUTTON", Kind.BUTTON);
        // The pane of a dialog: the window it fills is the dialog.
        know("DIALOG", Kind.FILLER);
        know("HYPERLINK", Kind.LINK);
        know("IMAGE_VIEW", Kind.IMAGE);
        know("INCREMENT_BUTTON", Kind.BUTTON);
        know("LIST_ITEM", Kind.LIST_ITEM);
        know("LIST_VIEW", Kind.LIST);
        know("MENU", Kind.MENU);
        know("MENU_BAR", Kind.MENU_BAR);
        know("MENU_BUTTON", Kind.BUTTON);
        know("MENU_ITEM", Kind.MENU_ITEM);
        know("PAGE_ITEM", Kind.BUTTON);
        know("PAGINATION", Kind.GROUPING);
        know("PASSWORD_FIELD", Kind.PASSWORD_ENTRY);
        know("PROGRESS_INDICATOR", Kind.PROGRESS_BAR);
        know("RADIO_BUTTON", Kind.RADIO_BUTTON);
        know("RADIO_MENU_ITEM", Kind.RADIO_MENU_ITEM);
        know("SCROLL_BAR", Kind.SCROLL_BAR);
        know("SCROLL_PANE", Kind.PANEL);
        know("SLIDER", Kind.SLIDER);
        know("SPINNER", Kind.SPIN_BUTTON);
        know("SPLIT_MENU_BUTTON", Kind.BUTTON);
        know("TAB_ITEM", Kind.TAB);
        know("TAB_PANE", Kind.TAB_LIST);
        know("TABLE_CELL", Kind.CELL);
        know("TABLE_COLUMN", Kind.COLUMN_HEADER);
        know("TABLE_VIEW", Kind.TABLE);
        // Words that are shown, not written: a label.
        know("TEXT", Kind.LABEL);
        know("TEXT_AREA", Kind.ENTRY);
        know("TEXT_FIELD", Kind.ENTRY);
        // The heading of a pane that folds: pressed to open and close it.
        know("TITLED_PANE", Kind.TOGGLE_BUTTON);
        know("TOGGLE_BUTTON", Kind.TOGGLE_BUTTON);
        know("TOOL_BAR", Kind.TOOL_BAR);
        know("TOOLTIP", Kind.TOOLTIP);
        know("TREE_ITEM", Kind.TREE_ITEM);
        know("TREE_TABLE_CELL", Kind.CELL);
        know("TREE_TABLE_VIEW", Kind.TABLE);
        know("TREE_VIEW", Kind.TREE);
    }

    static boolean isDialog(Window window) {
        if (!(window instanceof Stage)) {
            return false;
        }
        Scene scene = window.getScene();
        Parent root = scene == null ? null : scene.getRoot();
        if (root != null && Attr.role(root).equals("DIALOG")) {
            return true;
        }
        Object modality = Attr.call(window, "getModality");
        return modality != null && !"NONE".equals(String.valueOf(modality));
    }

    static int of(Item item) {
        if (item.isWindow()) {
            if (item.window instanceof PopupWindow) {
                return item.window.getClass().getName().endsWith(".Tooltip") ? Kind.TOOLTIP : Kind.FILLER;
            }
            return isDialog(item.window) ? Kind.DIALOG : Kind.WINDOW;
        }
        String role = item.role();
        Integer kind = ROLES.get(role);
        if (kind == null) {
            return Tree.passed(role) ? Kind.FILLER : Kind.PANEL;
        }
        return kind.intValue();
    }

    /** True for a node that is on the screen when its window is: neither it nor anything above it is hidden. */
    static boolean shown(Node node) {
        Node at = node;
        for (int levels = 0; at != null && levels < 256; levels++, at = at.getParent()) {
            if (!at.isVisible()) {
                return false;
            }
        }
        Window window = Tree.windowOf(node);
        return window != null && window.isShowing();
    }

    /** The box to tick inside a row; null when it has none. */
    static Node boxIn(Node cell) {
        return boxIn(cell, 0);
    }

    private static Node boxIn(Node in, int depth) {
        if (!(in instanceof Parent) || depth > 4) {
            return null;
        }
        try {
            for (Node node : ((Parent) in).getChildrenUnmodifiable()) {
                if (node == null || !node.isVisible()) {
                    continue;
                }
                if (Attr.role(node).equals("CHECK_BOX")) {
                    return node;
                }
                Node deeper = boxIn(node, depth + 1);
                if (deeper != null) {
                    return deeper;
                }
            }
        } catch (RuntimeException changing) {
            // None found.
        }
        return null;
    }

    static long states(Fx fx, Item item, int kind) {
        long bits = 0;
        if (item.isWindow()) {
            Window window = item.window;
            bits |= Kind.ENABLED | Kind.SENSITIVE;
            if (window.isShowing()) {
                bits |= Kind.VISIBLE | Kind.SHOWING;
            }
            if (window.isFocused()) {
                bits |= Kind.ACTIVE;
            }
            if (kind == Kind.DIALOG) {
                Object modality = Attr.call(window, "getModality");
                if (modality != null && !"NONE".equals(String.valueOf(modality))) {
                    bits |= Kind.MODAL;
                }
            }
            return bits;
        }
        Node node = item.node;
        if (node == null) {
            return bits;
        }
        String role = item.role();
        if (!node.isDisabled()) {
            bits |= Kind.ENABLED | Kind.SENSITIVE;
        }
        if (shown(node)) {
            bits |= Kind.VISIBLE | Kind.SHOWING;
        }
        if (node.isFocusTraversable() || item.isPart() || kind == Kind.TAB || kind == Kind.MENU_ITEM || kind == Kind.CHECK_MENU_ITEM || kind == Kind.RADIO_MENU_ITEM
                || kind == Kind.MENU) {
            bits |= Kind.FOCUSABLE;
        }
        if (fx.follow.isOn(item.ref)) {
            bits |= Kind.FOCUSED | Kind.FOCUSABLE;
        }
        Boolean selected = Attr.flag(node, "SELECTED");
        switch (kind) {
            case Kind.CHECK_BOX:
            case Kind.RADIO_BUTTON:
            case Kind.CHECK_MENU_ITEM:
            case Kind.RADIO_MENU_ITEM:
                if (Boolean.TRUE.equals(selected)) {
                    bits |= Kind.CHECKED;
                }
                if (Attr.is(node, "INDETERMINATE")) {
                    bits |= Kind.INDETERMINATE;
                }
                break;
            case Kind.TOGGLE_BUTTON:
                if (Boolean.TRUE.equals(selected) && !role.equals("TITLED_PANE")) {
                    bits |= Kind.PRESSED;
                }
                break;
            case Kind.TAB:
            case Kind.LIST_ITEM:
            case Kind.TREE_ITEM:
            case Kind.CELL:
                bits |= Kind.SELECTABLE;
                if (Boolean.TRUE.equals(selected)) {
                    bits |= Kind.SELECTED;
                }
                break;
            default:
                break;
        }
        if (kind == Kind.LIST_ITEM || kind == Kind.TREE_ITEM || kind == Kind.CELL) {
            Object toggled = Attr.get(node, "TOGGLE_STATE");
            Node box = toggled == null ? boxIn(node) : null;
            if (toggled != null) {
                bits |= Kind.CHECKABLE;
                String state = String.valueOf(toggled);
                bits |= state.equals("CHECKED") ? Kind.CHECKED : state.equals("INDETERMINATE") ? Kind.INDETERMINATE : 0;
            } else if (box != null) {
                bits |= Kind.CHECKABLE;
                if (Attr.is(box, "SELECTED")) {
                    bits |= Kind.CHECKED;
                }
                if (Attr.is(box, "INDETERMINATE")) {
                    bits |= Kind.INDETERMINATE;
                }
            }
        }
        // What opens and closes: not the leaves of a tree, nor a menu that only shows it has a list.
        // A cell of a tree table is asked through its row, which is what opens.
        Node opens = opener(node, role);
        Boolean expanded = Attr.flag(opens, "EXPANDED");
        boolean leaf = (kind == Kind.TREE_ITEM || kind == Kind.CELL) && !Boolean.FALSE.equals(Attr.flag(opens, "LEAF"));
        if (expanded != null && !leaf && kind != Kind.MENU && kind != Kind.MENU_ITEM) {
            bits |= Kind.EXPANDABLE | (expanded.booleanValue() ? Kind.EXPANDED : Kind.COLLAPSED);
        }
        if (role.equals("TEXT_FIELD") || role.equals("TEXT_AREA") || role.equals("PASSWORD_FIELD")) {
            bits |= Boolean.FALSE.equals(Attr.flag(node, "EDITABLE")) ? Kind.READ_ONLY : Kind.EDITABLE;
            if (role.equals("TEXT_AREA")) {
                bits |= Kind.MULTI_LINE;
            }
        } else if ((kind == Kind.COMBO_BOX || kind == Kind.SPIN_BUTTON) && Attr.yes(node, "isEditable")) {
            bits |= Kind.EDITABLE;
        }
        if (role.equals("MENU") || role.equals("MENU_BUTTON") || role.equals("SPLIT_MENU_BUTTON")) {
            bits |= Kind.HAS_POPUP;
        }
        if (kind == Kind.LINK && Attr.is(node, "VISITED")) {
            bits |= Kind.VISITED;
        }
        return bits;
    }

    /** What says whether `node` is open and takes the asking to open it: the row of a cell of a tree table, else itself. */
    static Node opener(Node node, String role) {
        if (role.equals("TREE_TABLE_CELL")) {
            Node row = node.getParent();
            if (row != null && Attr.role(row).equals("TREE_TABLE_ROW")) {
                return row;
            }
        }
        return node;
    }
}
