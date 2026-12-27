// What Auri is told of one object of a JavaFX program at once
// (crates/auri/src/java_wire.rs reads it).
package auri.java.fx;

import auri.java.Kind;
import auri.java.Ref;
import auri.java.Wire;

import java.awt.Rectangle;
import java.util.List;

import javafx.scene.Node;

final class Shot {
    private static final int FLAG_TOP_LEVEL = 1;
    private static final int FLAG_IN_MULTISELECT = 2;
    private static final int FLAG_HAS_TEXT = 4;
    private static final int FLAG_PROTECTED = 8;

    private final Fx fx;

    Shot(Fx fx) {
        this.fx = fx;
    }

    void write(Item item, Wire.Out out) {
        int kind = fx.kind(item);
        long states = Kinds.states(fx, item, kind);
        int[] source = {Words.NAME_OWN};
        String name = Words.name(item, kind, source);
        String description = Words.description(item);
        // A button drawn as a picture alone is called by what its tool tip says.
        if (name.isEmpty() && !description.isEmpty() && (kind == Kind.BUTTON || kind == Kind.TOGGLE_BUTTON || kind == Kind.IMAGE)) {
            name = description;
            description = "";
        }
        if (description.equals(name)) {
            description = "";
        }
        if (name.isEmpty()) {
            source[0] = Words.NAME_NONE;
        }
        out.object(item.ref);
        out.u8(kind);
        out.i64(states);
        out.text(name);
        out.u8(source[0]);
        out.text(description);
        value(item, kind, out);

        int[] place = place(item, kind);
        out.u16(place[0]);
        out.i32(place[1]).i32(place[2]);
        out.i32(fx.tree.childCount(item));

        Item parent = fx.tree.parent(item);
        out.object(parent == null ? (item.isWindow() ? Ref.APPLICATION : null) : parent.ref);

        int flags = 0;
        if (item.isWindow()) {
            flags |= FLAG_TOP_LEVEL;
        }
        if (item.isPart() && Attr.is(item.holder, "MULTIPLE_SELECTION")) {
            flags |= FLAG_IN_MULTISELECT;
        }
        if (Texts.has(item, kind)) {
            flags |= FLAG_HAS_TEXT;
        }
        if (kind == Kind.PASSWORD_ENTRY) {
            flags |= FLAG_PROTECTED;
        }
        out.u8(flags);
        out.text(Words.shortcut(item, kind));
        out.text(Words.placeholder(item));
    }

    /** How deep in a tree an object is, which one it is of those beside it, and how many those are; 0 for unknown. */
    private int[] place(Item item, int kind) {
        int level = 0;
        int position = 0;
        int size = 0;
        Node node = item.node;
        if (node == null) {
            return new int[] {0, 0, 0};
        }
        try {
            if (kind == Kind.TREE_ITEM || (kind == Kind.CELL && item.isPart() && item.role().equals("TREE_TABLE_CELL"))) {
                Node row = kind == Kind.TREE_ITEM ? node : node.getParent();
                int depth = row == null ? -1 : Attr.number(row, "DISCLOSURE_LEVEL", -1);
                if (depth >= 0) {
                    // A tree that does not show its root begins with what is in it.
                    boolean rootShown = item.holder == null || !Boolean.FALSE.equals(Attr.call(item.holder, "isShowRoot"));
                    level = Math.max(1, depth + (rootShown ? 1 : 0));
                }
                if (kind == Kind.TREE_ITEM) {
                    Object treeItem = Attr.call(node, "getTreeItem");
                    Object above = Attr.call(treeItem, "getParent");
                    Object beside = Attr.call(above, "getChildren");
                    if (beside instanceof List) {
                        position = ((List<?>) beside).indexOf(treeItem) + 1;
                        size = ((List<?>) beside).size();
                    } else if (treeItem != null) {
                        position = 1;
                        size = 1;
                    }
                }
            } else if (kind == Kind.LIST_ITEM && item.isPart()) {
                position = item.index + 1;
                size = Tree.rows(item.holder);
            } else if (kind == Kind.TAB) {
                Item pane = fx.tree.parent(item);
                if (pane != null) {
                    int at = 0;
                    for (Node beside : fx.tree.nodesIn(pane)) {
                        if (Attr.role(beside).equals("TAB_ITEM")) {
                            size++;
                            if (beside == node) {
                                at = size;
                            }
                        }
                    }
                    position = at;
                }
            } else if (kind == Kind.RADIO_BUTTON) {
                Object group = Attr.call(node, "getToggleGroup");
                Object buttons = Attr.call(group, "getToggles");
                if (buttons instanceof List) {
                    position = ((List<?>) buttons).indexOf(node) + 1;
                    size = ((List<?>) buttons).size();
                }
            }
        } catch (RuntimeException unknown) {
            // Told without its place.
        }
        if (position <= 0 || size < position) {
            position = 0;
            size = 0;
        }
        return new int[] {Math.min(level, 0xffff), position, size};
    }

    /** What a control that is chosen from shows as chosen. */
    static String chosen(Node node) {
        Object editor = Attr.yes(node, "isEditable") ? Attr.call(node, "getEditor") : null;
        if (editor != null) {
            return Words.plain(Attr.string(editor, "getText"));
        }
        Object value = Attr.call(node, "getValue");
        if (value == null) {
            return "";
        }
        // As the program writes its values, when it says how.
        Object converter = Attr.call(node, "getConverter");
        if (converter != null) {
            try {
                // Through the public class every converter is one of: a program's own need not be reachable.
                Class<?> type = converter.getClass();
                while (type.getSuperclass() != null && !type.getName().equals("javafx.util.StringConverter")) {
                    type = type.getSuperclass();
                }
                java.lang.reflect.Method write = type.getMethod("toString", Object.class);
                Object written = write.invoke(converter, value);
                if (written instanceof String) {
                    return Words.plain((String) written);
                }
            } catch (Exception | LinkageError unwritten) {
                // As the value writes itself.
            }
        }
        // A program that says nothing of how: what the control shows.
        String given = Words.plain(node.getAccessibleText());
        String shown = Words.plain(Attr.text(node, "TEXT"));
        return !shown.isEmpty() && !shown.equals(given) ? shown : Words.plain(String.valueOf(value));
    }

    /** The value of an object: a byte of what follows (1 a number with its least and most, 2 a text). */
    static void value(Item item, int kind, Wire.Out out) {
        Node node = item.node;
        Double current = null;
        double minimum = 0;
        double maximum = 0;
        String text = "";
        if (node != null) {
            if (kind == Kind.SLIDER || kind == Kind.SCROLL_BAR) {
                current = Attr.real(node, "VALUE");
                Double least = Attr.real(node, "MIN_VALUE");
                Double most = Attr.real(node, "MAX_VALUE");
                minimum = least == null ? 0 : least.doubleValue();
                maximum = most == null ? 0 : most.doubleValue();
            } else if (kind == Kind.PROGRESS_BAR) {
                Double done = Attr.is(node, "INDETERMINATE") ? null : Attr.real(node, "VALUE");
                Double most = Attr.real(node, "MAX_VALUE");
                double whole = most == null || most.doubleValue() <= 0 ? 1 : most.doubleValue();
                if (done != null && done.doubleValue() >= 0) {
                    // As a share of a hundred: JavaFX counts progress from nothing to one.
                    current = Double.valueOf(Math.rint(Math.min(1, done.doubleValue() / whole) * 100));
                    maximum = 100;
                }
            } else if (kind == Kind.SPIN_BUTTON) {
                text = chosen(node);
            } else if (kind == Kind.COMBO_BOX) {
                text = chosen(node);
            }
        }
        if (current != null && (current.isNaN() || current.isInfinite())) {
            current = null;
        }
        int flags = (current != null ? 1 : 0) | (!text.isEmpty() ? 2 : 0);
        out.u8(flags);
        if (current != null) {
            out.f64(current.doubleValue());
            out.f64(Double.isNaN(minimum) || Double.isInfinite(minimum) ? 0 : minimum);
            out.f64(Double.isNaN(maximum) || Double.isInfinite(maximum) ? 0 : maximum);
        }
        if (!text.isEmpty()) {
            out.text(text);
        }
    }

    /** One object as the review of a window needs it: what it is, where, and what is in it. */
    void outline(Item item, int most, Wire.Out out) {
        int kind = fx.kind(item);
        out.object(item.ref);
        out.u8(kind);
        out.i64(Kinds.states(fx, item, kind));
        int[] source = {Words.NAME_OWN};
        out.text(Words.name(item, kind, source));
        Rectangle area = Geo.inWindow(item);
        out.bool(area != null);
        out.rect(area);
        List<Ref> children = fx.tree.children(item, 0, most);
        out.i32(fx.tree.childCount(item));
        out.u16(children.size());
        for (Ref child : children) {
            out.object(child);
        }
        String role = item.role();
        boolean clips = role.equals("SCROLL_PANE") || role.equals("TEXT_AREA") || Tree.holdsRows(role);
        out.u8((Texts.has(item, kind) ? 1 : 0) | (clips ? 2 : 0));
        Ref labelled = null;
        if (kind == Kind.LABEL && item.node != null) {
            Object target = Attr.call(item.node, "getLabelFor");
            if (target instanceof Node && ((Node) target).getScene() != null) {
                Item named = fx.tree.exposed((Node) target);
                labelled = named == null ? null : named.ref;
            }
        }
        out.object(labelled);
        value(item, kind, out);
    }
}
