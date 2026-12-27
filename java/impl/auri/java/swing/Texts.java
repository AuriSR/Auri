// The text of a Swing object: its caret and selection, its lines as the
// screen shows them, and where its characters are. A Swing text component
// is read through its document and its views; a component that keeps its
// text elsewhere (an editor of an IDE) through what it offers the Java
// Accessibility API. What a password field holds is never read: it is told
// as the characters it shows in place of what was typed.
package auri.java.swing;

import auri.java.Kind;
import auri.java.Link;
import auri.java.Wire;

import java.awt.Component;
import java.awt.Point;
import java.awt.Rectangle;

import javax.accessibility.AccessibleContext;
import javax.accessibility.AccessibleEditableText;
import javax.accessibility.AccessibleExtendedText;
import javax.accessibility.AccessibleRole;
import javax.accessibility.AccessibleText;
import javax.accessibility.AccessibleTextSequence;
import javax.swing.JPasswordField;
import javax.swing.text.BadLocationException;
import javax.swing.text.Document;
import javax.swing.text.Element;
import javax.swing.text.JTextComponent;
import javax.swing.text.Utilities;

final class Texts {
    /** Read a character at a time, where a component offers nothing better: so many at most. */
    private static final int MOST_BY_CHARACTER = 4096;
    /** How far a paragraph's ends are looked for from a place in it. */
    private static final int PARAGRAPH_REACH = 16_384;

    private Texts() {
    }

    static boolean has(Node node, int role) {
        if (node.context == null || !(Kind.isText(role) || role == Kind.SPIN_BUTTON)) {
            return false;
        }
        try {
            return node.context.getAccessibleText() != null;
        } catch (RuntimeException e) {
            return false;
        }
    }

    /** The Swing text component itself, when the object is one that keeps its text in its document. */
    static JTextComponent swing(Node node) {
        if (!node.whole() || !(node.owner instanceof JTextComponent) || node.context == null) {
            return null;
        }
        // One whose own class answers for its text (an IDE's editor) is asked through that.
        return node.context.getClass().getName().startsWith("javax.swing.") ? (JTextComponent) node.owner : null;
    }

    static boolean secret(Node node) {
        if (node.component() instanceof JPasswordField) {
            return true;
        }
        try {
            return node.context != null && node.context.getAccessibleRole() == AccessibleRole.PASSWORD_TEXT;
        } catch (RuntimeException e) {
            return true;
        }
    }

    private static AccessibleText offered(Node node) throws Link.Unsupported {
        AccessibleText text = node.context == null ? null : node.context.getAccessibleText();
        if (text == null) {
            throw new Link.Unsupported();
        }
        return text;
    }

    static int length(Node node) throws Link.Unsupported {
        JTextComponent swing = swing(node);
        return swing != null ? swing.getDocument().getLength() : Math.max(0, offered(node).getCharCount());
    }

    static void state(Node node, Wire.Out out) throws Link.Unsupported {
        JTextComponent swing = swing(node);
        int length;
        int caret;
        int start;
        int end;
        if (swing != null) {
            length = swing.getDocument().getLength();
            caret = swing.getCaretPosition();
            start = swing.getSelectionStart();
            end = swing.getSelectionEnd();
        } else {
            AccessibleText text = offered(node);
            length = Math.max(0, text.getCharCount());
            caret = text.getCaretPosition();
            start = text.getSelectionStart();
            end = text.getSelectionEnd();
        }
        boolean selected = start >= 0 && end > start && end <= length;
        out.i32(Math.max(0, Math.min(caret, length))).i32(length).i32(selected ? start : -1).i32(selected ? end : -1);
    }

    /** Where the caret is. */
    static int caret(Node node) throws Link.Unsupported {
        JTextComponent swing = swing(node);
        return swing != null ? swing.getCaretPosition() : offered(node).getCaretPosition();
    }

    /** The text in `start..end`, as it is shown. */
    static String range(Node node, int start, int end) throws Link.Unsupported {
        int length = length(node);
        start = Math.max(0, Math.min(start, length));
        end = Math.max(start, Math.min(end, length));
        if (end - start > Wire.MOST_TEXT) {
            end = start + Wire.MOST_TEXT;
        }
        if (start == end) {
            return "";
        }
        if (secret(node)) {
            char shown = node.component() instanceof JPasswordField ? ((JPasswordField) node.component()).getEchoChar() : '*';
            StringBuilder masked = new StringBuilder(end - start);
            for (int i = start; i < end; i++) {
                masked.append(shown == 0 ? '*' : shown);
            }
            return masked.toString();
        }
        JTextComponent swing = swing(node);
        if (swing != null) {
            try {
                return swing.getDocument().getText(start, end - start);
            } catch (BadLocationException e) {
                return "";
            }
        }
        AccessibleText text = offered(node);
        String read = null;
        if (text instanceof AccessibleExtendedText) {
            read = ((AccessibleExtendedText) text).getTextRange(start, end);
        } else if (text instanceof AccessibleEditableText) {
            read = ((AccessibleEditableText) text).getTextRange(start, end);
        }
        if (read != null) {
            return read;
        }
        StringBuilder each = new StringBuilder();
        for (int i = start; i < end && i - start < MOST_BY_CHARACTER; i++) {
            String c = text.getAtIndex(AccessibleText.CHARACTER, i);
            each.append(c == null || c.isEmpty() ? " " : c);
        }
        return each.toString();
    }

    /** The line (as the screen shows it) or the paragraph at `offset`: where it starts and ends. */
    static int[] unit(Node node, int offset, boolean line) throws Link.Unsupported {
        int length = length(node);
        offset = Math.max(0, Math.min(offset, length));
        JTextComponent swing = swing(node);
        if (swing != null) {
            Document document = swing.getDocument();
            Element root = document.getDefaultRootElement();
            Element paragraph = root.getElementCount() == 0 ? root : root.getElement(root.getElementIndex(offset));
            int from = Math.max(0, paragraph.getStartOffset());
            int to = Math.max(from, Math.min(paragraph.getEndOffset(), length));
            if (!line) {
                return new int[] {from, to};
            }
            try {
                int rowStart = Utilities.getRowStart(swing, offset);
                int rowEnd = Utilities.getRowEnd(swing, offset);
                if (rowStart >= 0 && rowEnd >= rowStart) {
                    // A row never reaches over the end of a line of the document, whatever a
                    // component that is not laid out says; it takes the break that ends it.
                    return new int[] {Math.max(from, rowStart), Math.min(to, rowEnd + 1)};
                }
            } catch (BadLocationException | RuntimeException ignored) {
                // Not laid out: the line of the document.
            }
            return new int[] {from, to};
        }
        AccessibleText text = offered(node);
        if (text instanceof AccessibleExtendedText && length > 0) {
            // The place after the last character is in the last line.
            AccessibleTextSequence found = ((AccessibleExtendedText) text).getTextSequenceAt(AccessibleExtendedText.LINE, Math.min(offset, length - 1));
            if (found != null && found.startIndex >= 0 && found.endIndex >= found.startIndex && found.endIndex <= length) {
                return new int[] {found.startIndex, found.endIndex};
            }
        }
        // Between the line breaks around it.
        // A text that gives its characters one by one is read no further than that way reaches.
        boolean whole = text instanceof AccessibleExtendedText || text instanceof AccessibleEditableText;
        int reach = whole ? PARAGRAPH_REACH : MOST_BY_CHARACTER / 2;
        int from = Math.max(0, offset - reach);
        int to = Math.min(length, offset + reach);
        String around = range(node, from, to);
        int at = Math.min(offset - from, around.length());
        int start = around.lastIndexOf('\n', at - 1) + 1;
        int end = around.indexOf('\n', at);
        end = end < 0 ? around.length() : end + 1;
        return new int[] {from + start, from + end};
    }

    static void setCaret(Node node, int offset) throws Link.Unsupported {
        int length = length(node);
        offset = Math.max(0, Math.min(offset, length));
        JTextComponent swing = swing(node);
        if (swing != null) {
            swing.setCaretPosition(offset);
            return;
        }
        if (node.component() instanceof JTextComponent) {
            ((JTextComponent) node.component()).setCaretPosition(offset);
            return;
        }
        AccessibleText text = offered(node);
        if (!(text instanceof AccessibleEditableText)) {
            throw new Link.Unsupported();
        }
        ((AccessibleEditableText) text).selectText(offset, offset);
    }

    static boolean insert(Node node, int offset, String inserted) {
        try {
            AccessibleContext context = node.context;
            AccessibleEditableText editable = context == null ? null : context.getAccessibleEditableText();
            if (editable == null || secret(node)) {
                return false;
            }
            JTextComponent swing = swing(node);
            if (swing != null && (!swing.isEditable() || !swing.isEnabled())) {
                return false;
            }
            editable.insertTextAtIndex(Math.max(0, Math.min(offset, length(node))), inserted);
            return true;
        } catch (Exception e) {
            return false;
        }
    }

    /** Where the character at `offset` is, in the window. */
    static Rectangle characterArea(Node node, int offset) throws Link.Unsupported {
        Component component = node.owner;
        Rectangle local = null;
        JTextComponent swing = swing(node);
        try {
            if (swing != null) {
                Rectangle at = swing.modelToView(Math.max(0, Math.min(offset, swing.getDocument().getLength())));
                if (at != null && offset < swing.getDocument().getLength()) {
                    Rectangle next = swing.modelToView(offset + 1);
                    // The next character on the same row says how wide this one is.
                    if (next != null && next.y == at.y && next.x > at.x) {
                        at.width = next.x - at.x;
                    }
                }
                local = at;
            } else {
                local = offered(node).getCharacterBounds(offset);
            }
        } catch (BadLocationException | RuntimeException ignored) {
            // No place.
        }
        if (local == null) {
            throw new Link.Unsupported();
        }
        if (local.width <= 0) {
            local.width = 1;
        }
        Rectangle area = Geometry.inWindow(component, local);
        if (area == null) {
            throw new Link.Unsupported();
        }
        return area;
    }

    static Rectangle rangeArea(Node node, int start, int end) throws Link.Unsupported {
        AccessibleText text = node.context == null ? null : node.context.getAccessibleText();
        if (text instanceof AccessibleExtendedText && end > start) {
            try {
                Rectangle local = ((AccessibleExtendedText) text).getTextBounds(start, end - 1);
                Rectangle area = local == null ? null : Geometry.inWindow(node.owner, local);
                if (area != null) {
                    return area;
                }
            } catch (RuntimeException ignored) {
                // Made of its first and last character below.
            }
        }
        Rectangle first = characterArea(node, start);
        if (end - 1 > start) {
            first = first.union(characterArea(node, end - 1));
        }
        return first;
    }

    static int offsetAt(Node node, int x, int y) throws Link.Unsupported {
        Point local = Geometry.fromWindow(node.owner, x, y);
        if (local == null) {
            throw new Link.Unsupported();
        }
        JTextComponent swing = swing(node);
        int offset = swing != null ? swing.viewToModel(local) : offered(node).getIndexAtPoint(local);
        if (offset < 0) {
            throw new Link.Unsupported();
        }
        return offset;
    }
}
