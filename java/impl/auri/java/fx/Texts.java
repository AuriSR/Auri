// The text of a JavaFX control, its caret and its selection. JavaFX's own
// text controls and those a program brings (code editors built on other
// libraries) offer the same by the same names, so they are read alike. What
// a password field holds is never read: it is told as it is shown.
package auri.java.fx;

import auri.java.Kind;
import auri.java.Link;
import auri.java.Wire;

import java.awt.Rectangle;

import javafx.geometry.Bounds;
import javafx.geometry.Point2D;
import javafx.scene.Node;
import javafx.scene.text.Font;

final class Texts {
    private Texts() {
    }

    /** As far around a place as a line is looked for. */
    private static final int LINE_REACH = 32_768;

    /** True for a control that offers its text and its caret itself. */
    static boolean offers(Object control) {
        return Attr.has(control, "getText") && Attr.has(control, "getCaretPosition");
    }

    /** The control that holds the text of an object: itself, or the box of one that is written into; null for none. */
    static Node field(Item item) {
        Node node = item.node;
        if (node == null) {
            return null;
        }
        if (offers(node)) {
            return node;
        }
        if (Attr.yes(node, "isEditable")) {
            Object editor = Attr.call(node, "getEditor");
            if (editor instanceof Node && offers(editor)) {
                return (Node) editor;
            }
        }
        return null;
    }

    static boolean has(Item item, int kind) {
        return (Kind.isText(kind) || kind == Kind.COMBO_BOX || kind == Kind.SPIN_BUTTON) && field(item) != null;
    }

    static boolean secret(Node field) {
        return Attr.role(field).equals("PASSWORD_FIELD");
    }

    private static Node wanted(Item item) throws Link.Unsupported {
        Node field = field(item);
        if (field == null) {
            throw new Link.Unsupported();
        }
        return field;
    }

    /** All of the text, as the program keeps it. */
    static String all(Node field) {
        return Attr.string(field, "getText");
    }

    static int caret(Node field) {
        return Math.max(0, Attr.whole(field, "getCaretPosition", 0));
    }

    /** Where the selection begins and ends; both the caret when nothing is selected. */
    static int[] selection(Node field) {
        Object range = Attr.call(field, "getSelection");
        int start = Attr.whole(range, "getStart", -1);
        int end = Attr.whole(range, "getEnd", -1);
        if (start < 0 || end < start) {
            int caret = caret(field);
            return new int[] {caret, caret};
        }
        return new int[] {start, end};
    }

    static void state(Item item, Wire.Out out) throws Link.Unsupported {
        Node field = wanted(item);
        int length = all(field).length();
        int[] selection = selection(field);
        boolean selected = selection[1] > selection[0] && selection[1] <= length;
        out.i32(Math.min(caret(field), length)).i32(length).i32(selected ? selection[0] : -1).i32(selected ? selection[1] : -1);
    }

    static String shown(Node field, String text) {
        if (!secret(field)) {
            return text;
        }
        StringBuilder masked = new StringBuilder(text.length());
        for (int i = 0; i < text.length(); i++) {
            masked.append('*');
        }
        return masked.toString();
    }

    static String range(Item item, int start, int end) throws Link.Unsupported {
        Node field = wanted(item);
        String text = all(field);
        int from = Math.max(0, Math.min(start, text.length()));
        int to = Math.max(from, Math.min(end, text.length()));
        return shown(field, text.substring(from, to));
    }

    /** The line around a place as it is drawn (`line`), or as it is written, between two line breaks. */
    static int[] unit(Item item, int offset, boolean line) throws Link.Unsupported {
        Node field = wanted(item);
        String text = all(field);
        int length = text.length();
        int at = Math.max(0, Math.min(offset, length));
        int from = Math.max(0, at - LINE_REACH);
        int start = text.lastIndexOf('\n', at - 1) + 1;
        start = Math.max(start, from);
        int end = text.indexOf('\n', at);
        end = end < 0 || end - at > LINE_REACH ? Math.min(length, at + LINE_REACH) : end + 1;
        if (!line) {
            return new int[] {start, end};
        }
        // The row a long line is folded into, where the control tells its rows.
        int row = Attr.number(field, "LINE_FOR_OFFSET", -1, Integer.valueOf(Math.min(at, Math.max(0, length - 1))));
        if (row >= 0) {
            int rowStart = Attr.number(field, "LINE_START", -1, Integer.valueOf(row));
            int rowEnd = Attr.number(field, "LINE_END", -1, Integer.valueOf(row));
            if (rowStart >= 0 && rowEnd >= rowStart && rowStart <= at && rowEnd <= length) {
                // A row never reaches over the end of the line it is of; it takes the break that ends it.
                int to = rowEnd < length && text.charAt(rowEnd) == '\n' ? rowEnd + 1 : rowEnd;
                if (at <= to) {
                    return new int[] {Math.max(start, rowStart), Math.min(end, Math.max(to, rowStart))};
                }
            }
        }
        return new int[] {start, end};
    }

    static void setCaret(Item item, int offset) throws Link.Unsupported {
        Node field = wanted(item);
        int at = Math.max(0, Math.min(offset, all(field).length()));
        if (!Attr.callWith(field, "positionCaret", at) && !Attr.callWith(field, "moveTo", at) && !Attr.callWith(field, "selectRange", at, at)) {
            throw new Link.Unsupported();
        }
    }

    static boolean insert(Item item, int offset, String text) throws Link.Unsupported {
        Node field = wanted(item);
        if (secret(field) || !Attr.yes(field, "isEditable") || field.isDisabled()) {
            return false;
        }
        int at = Math.max(0, Math.min(offset, all(field).length()));
        return Attr.callWith(field, "insertText", at, text);
    }

    private static Rectangle area(Node field, int start, int end) {
        Object found = Attr.get(field, "BOUNDS_FOR_RANGE", Integer.valueOf(start), Integer.valueOf(end));
        Bounds[] parts = found instanceof Bounds[] ? (Bounds[]) found : null;
        if (parts == null || parts.length == 0) {
            Object one = Attr.call(Attr.callOne(field, "getCharacterBoundsOnScreen", start, end + 1), "get");
            parts = one instanceof Bounds ? new Bounds[] {(Bounds) one} : null;
        }
        if (parts == null) {
            return null;
        }
        double minX = Double.MAX_VALUE;
        double minY = Double.MAX_VALUE;
        double maxX = -Double.MAX_VALUE;
        double maxY = -Double.MAX_VALUE;
        for (Bounds part : parts) {
            if (part == null) {
                continue;
            }
            minX = Math.min(minX, part.getMinX());
            minY = Math.min(minY, part.getMinY());
            maxX = Math.max(maxX, part.getMaxX());
            maxY = Math.max(maxY, part.getMaxY());
        }
        if (maxX < minX || maxY < minY) {
            return null;
        }
        return Geo.inWindow(Tree.windowOf(field), minX, minY, maxX - minX, maxY - minY);
    }

    /** Where a character is in its window. JavaFX takes the last place of a range as part of it. */
    static Rectangle characterArea(Item item, int offset) throws Link.Unsupported {
        Node field = wanted(item);
        int length = all(field).length();
        if (offset < 0 || offset >= length) {
            return null;
        }
        return area(field, offset, offset);
    }

    static Rectangle rangeArea(Item item, int start, int end) throws Link.Unsupported {
        Node field = wanted(item);
        int length = all(field).length();
        int from = Math.max(0, Math.min(start, length));
        int to = Math.max(from, Math.min(end, length));
        return to == from ? null : area(field, from, to - 1);
    }

    /** The place in the text at a point of the window; -1 for none. */
    static int offsetAt(Item item, int x, int y) throws Link.Unsupported {
        Node field = wanted(item);
        if (Tree.windowOf(field) == null) {
            return -1;
        }
        double[] at = Geo.toScreen(Tree.windowOf(field), x, y);
        Bounds area = Geo.bounds(field);
        if (area == null || at[0] < area.getMinX() || at[0] > area.getMaxX() || at[1] < area.getMinY() || at[1] > area.getMaxY()) {
            return -1;
        }
        int offset = Attr.number(field, "OFFSET_AT_POINT", -1, new Point2D(at[0], at[1]));
        return offset < 0 || offset > all(field).length() ? -1 : offset;
    }

    /** How the text is written: one way throughout, in what JavaFX offers. */
    static void format(Item item, Wire.Out out) throws Link.Unsupported {
        Node field = wanted(item);
        Object found = Attr.get(field, "FONT");
        if (!(found instanceof Font)) {
            found = Attr.call(field, "getFont");
        }
        if (!(found instanceof Font)) {
            throw new Link.Unsupported();
        }
        Font font = (Font) found;
        String style = font.getStyle() == null ? "" : font.getStyle().toLowerCase(java.util.Locale.ROOT);
        int flags = (style.contains("bold") ? 1 : 0) | (style.contains("italic") || style.contains("oblique") ? 2 : 0);
        double size = font.getSize();
        String points = size == Math.rint(size) ? String.valueOf((long) size) : String.valueOf(size);
        out.i32(0).i32(all(field).length()).u8(flags);
        out.text(font.getFamily() == null ? "" : font.getFamily()).text(points);
        out.bool(false).bool(false).u8(0);
    }
}
