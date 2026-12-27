// What a Swing object is called, where the Java Accessibility API does not
// say: a field is called by the label that stands before it, an item whose
// drawing component says nothing by what its model holds; and the key that
// operates an object, in Auri's spelling.
package auri.java.swing;

import auri.java.Kind;

import java.awt.Component;
import java.awt.Container;
import java.awt.Rectangle;
import java.awt.event.InputEvent;
import java.awt.event.KeyEvent;

import javax.accessibility.AccessibleContext;
import javax.swing.AbstractButton;
import javax.swing.JComboBox;
import javax.swing.JComponent;
import javax.swing.JLabel;
import javax.swing.JList;
import javax.swing.JMenu;
import javax.swing.JMenuItem;
import javax.swing.JScrollPane;
import javax.swing.JSpinner;
import javax.swing.JTabbedPane;
import javax.swing.JTable;
import javax.swing.JTree;
import javax.swing.JViewport;
import javax.swing.KeyStroke;
import javax.swing.tree.TreePath;

final class Names {
    /** Labels looked at, at most, for the one that stands before a field. */
    private static final int MOST_LABELS = 200;
    /** The longest name, description or value told of an object: its text is asked for by itself. */
    private static final int MOST_NAMED = 4000;

    private Names() {
    }

    /** Text as it is read: without the markup Swing draws it with, in one line of single spaces. */
    static String plain(String text) {
        if (text == null) {
            return "";
        }
        String s = text;
        if (s.length() >= 6 && s.regionMatches(true, 0, "<html", 0, 5)) {
            StringBuilder out = new StringBuilder(s.length());
            boolean tag = false;
            for (int i = 0; i < s.length(); i++) {
                char c = s.charAt(i);
                if (c == '<') {
                    tag = true;
                    out.append(' ');
                } else if (c == '>') {
                    tag = false;
                } else if (!tag) {
                    out.append(c);
                }
            }
            s = out.toString().replace("&nbsp;", " ").replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"");
        }
        StringBuilder out = new StringBuilder(s.length());
        boolean space = false;
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (Character.isWhitespace(c) || c == ' ') {
                space = out.length() > 0;
            } else {
                if (space) {
                    out.append(' ');
                    space = false;
                }
                out.append(c);
                if (out.length() >= MOST_NAMED) {
                    break;
                }
            }
        }
        return Kind.spoken(out.toString()).trim();
    }

    /** The name the API gives; empty when it gives none or fails. */
    static String said(AccessibleContext context) {
        if (context == null) {
            return "";
        }
        try {
            return plain(context.getAccessibleName());
        } catch (RuntimeException e) {
            return "";
        }
    }

    static String description(AccessibleContext context) {
        if (context == null) {
            return "";
        }
        try {
            return plain(context.getAccessibleDescription());
        } catch (RuntimeException e) {
            return "";
        }
    }

    /**
     * What an item is called by what its model holds, for an item whose drawing component says nothing: the
     * item of a list, the node of a tree, the cell of a table.
     */
    static String ofModel(Node node) {
        // What is drawn as a check box says its value by being checked.
        if (node.whole() || Roles.drawnAsCheckBox(node.context)) {
            return "";
        }
        try {
            int[] path = node.ref.path;
            int last = path[path.length - 1];
            if (node.owner instanceof JList && path.length == 1) {
                JList<?> list = (JList<?>) node.owner;
                Object value = last < list.getModel().getSize() ? list.getModel().getElementAt(last) : null;
                return value == null ? "" : inList(list, value, last);
            }
            if (node.owner instanceof JTable && path.length == 1) {
                JTable table = (JTable) node.owner;
                int columns = table.getColumnCount();
                if (columns > 0 && last / columns < table.getRowCount()) {
                    // A cell drawn as a password is one: what it holds is not said.
                    if (table.getCellRenderer(last / columns, last % columns) instanceof javax.swing.JPasswordField) {
                        return "";
                    }
                    Object value = table.getValueAt(last / columns, last % columns);
                    return value == null ? "" : plain(String.valueOf(value));
                }
                return "";
            }
            if (node.owner instanceof JTree) {
                JTree tree = (JTree) node.owner;
                TreePath treePath = Trees.pathOf(tree, path);
                if (treePath != null) {
                    Object value = treePath.getLastPathComponent();
                    int row = tree.getRowForPath(treePath);
                    return plain(tree.convertValueToText(value, false, tree.isExpanded(treePath), tree.getModel().isLeaf(value), row, false));
                }
            }
        } catch (RuntimeException ignored) {
            // The model changed under the question: no name.
        }
        return "";
    }

    /**
     * What an item of a list is called: what the list draws for it, and what its model holds where the
     * drawing says nothing. A program's own model often holds an object whose text is not meant to be read.
     */
    @SuppressWarnings({"unchecked", "rawtypes"})
    static String inList(JList list, Object value, int index) {
        try {
            javax.swing.ListCellRenderer renderer = list.getCellRenderer();
            if (renderer != null) {
                String shown = drawn(renderer.getListCellRendererComponent(list, value, index, false, false));
                if (!shown.isEmpty()) {
                    return shown;
                }
            }
        } catch (RuntimeException | LinkageError | AssertionError notDrawn) {
            // By what the model holds.
        }
        return plain(String.valueOf(value));
    }

    /** The words a component that draws an item shows: its own, or those of the parts it is put together from. */
    static String drawn(Component drawing) {
        StringBuilder words = new StringBuilder();
        drawn(drawing, words, new int[1]);
        return words.toString();
    }

    private static void drawn(Component c, StringBuilder words, int[] looked) {
        if (c == null || looked[0]++ >= MOST_LABELS || !c.isVisible() || c instanceof javax.swing.JPasswordField) {
            return;
        }
        String text = null;
        if (c instanceof JLabel) {
            text = ((JLabel) c).getText();
        } else if (c instanceof AbstractButton) {
            text = ((AbstractButton) c).getText();
        } else if (c instanceof javax.swing.text.JTextComponent) {
            text = ((javax.swing.text.JTextComponent) c).getText();
        }
        boolean parts = c instanceof Container && ((Container) c).getComponentCount() > 0;
        if ((text == null || text.trim().isEmpty()) && !parts) {
            text = said(c.getAccessibleContext());
        }
        text = text == null ? "" : plain(text);
        if (!text.isEmpty()) {
            if (words.length() > 0) {
                words.append(' ');
            }
            words.append(text);
        }
        if (parts) {
            for (Component part : ((Container) c).getComponents()) {
                drawn(part, words, looked);
            }
        }
    }

    /**
     * The label that stands before a field that has no name: the nearest label of the same container that is
     * to its left on its line, or above it, and that labels nothing else. A field inside a combo box or a
     * spinner is looked for by the box.
     */
    static String labelBefore(Component field) {
        Component target = field;
        Container up = field.getParent();
        // A list or a text in a scroll pane: its label stands before the pane.
        if (up instanceof JViewport && up.getParent() instanceof JScrollPane) {
            target = up.getParent();
        }
        int levels = 0;
        for (Container a = field.getParent(); a != null && levels < 4; a = a.getParent(), levels++) {
            if (a instanceof JComboBox || a instanceof JSpinner) {
                target = a;
                break;
            }
        }
        Container holder = target.getParent();
        if (holder == null || !target.isShowing()) {
            return "";
        }
        Rectangle place = target.getBounds();
        JLabel best = null;
        long bestDistance = Long.MAX_VALUE;
        int n = Math.min(holder.getComponentCount(), MOST_LABELS);
        for (int i = 0; i < n; i++) {
            Component c = holder.getComponent(i);
            if (!(c instanceof JLabel) || !c.isVisible()) {
                continue;
            }
            JLabel label = (JLabel) c;
            if (label.getLabelFor() != null && label.getLabelFor() != target && label.getLabelFor() != field) {
                continue;
            }
            String text = label.getText();
            if (text == null || text.trim().isEmpty()) {
                continue;
            }
            Rectangle at = label.getBounds();
            long distance;
            boolean sameLine = at.y < place.y + place.height && place.y < at.y + at.height;
            if (sameLine && at.x + at.width <= place.x + 4) {
                distance = place.x - (at.x + at.width);
            } else if (at.y + at.height <= place.y + 4 && at.x < place.x + place.width && place.x < at.x + Math.max(at.width, 1)) {
                // Above it: further than any label on its own line.
                distance = 10_000L + (place.y - (at.y + at.height));
            } else {
                continue;
            }
            if (distance < bestDistance) {
                bestDistance = distance;
                best = label;
            }
        }
        if (best == null) {
            return "";
        }
        return plain(best.getText());
    }

    /** The key that operates the object: `"control+N"`, `"alt+D"`, a bare letter in an open menu. Empty for none. */
    static String shortcut(Node node) {
        try {
            if (!node.whole()) {
                if (node.owner instanceof JTabbedPane && node.ref.path.length == 1) {
                    int mnemonic = ((JTabbedPane) node.owner).getMnemonicAt(node.ref.path[0]);
                    return mnemonic > 0 ? "alt+" + key(mnemonic) : "";
                }
                return "";
            }
            Component c = node.owner;
            if (c instanceof JMenuItem && !(c instanceof JMenu)) {
                KeyStroke accelerator = ((JMenuItem) c).getAccelerator();
                if (accelerator != null) {
                    return stroke(accelerator);
                }
            }
            if (c instanceof AbstractButton) {
                int mnemonic = ((AbstractButton) c).getMnemonic();
                if (mnemonic > 0) {
                    boolean inMenu = c instanceof JMenuItem && !(c instanceof JMenu && ((JMenu) c).isTopLevelMenu());
                    return inMenu ? key(mnemonic) : "alt+" + key(mnemonic);
                }
                return "";
            }
            if (c instanceof JComponent) {
                Object label = ((JComponent) c).getClientProperty("labeledBy");
                if (label instanceof JLabel && ((JLabel) label).getDisplayedMnemonic() > 0) {
                    return "alt+" + key(((JLabel) label).getDisplayedMnemonic());
                }
            }
        } catch (RuntimeException ignored) {
            // No key.
        }
        return "";
    }

    private static String stroke(KeyStroke stroke) {
        StringBuilder s = new StringBuilder();
        int modifiers = stroke.getModifiers();
        if ((modifiers & (InputEvent.CTRL_DOWN_MASK | InputEvent.CTRL_MASK)) != 0) {
            s.append("control+");
        }
        if ((modifiers & (InputEvent.ALT_DOWN_MASK | InputEvent.ALT_MASK)) != 0) {
            s.append("alt+");
        }
        if ((modifiers & (InputEvent.SHIFT_DOWN_MASK | InputEvent.SHIFT_MASK)) != 0) {
            s.append("shift+");
        }
        if ((modifiers & (InputEvent.META_DOWN_MASK | InputEvent.META_MASK)) != 0) {
            s.append("super+");
        }
        if (stroke.getKeyCode() == KeyEvent.VK_UNDEFINED) {
            char typed = stroke.getKeyChar();
            return typed == KeyEvent.CHAR_UNDEFINED ? "" : s.append(Character.toUpperCase(typed)).toString();
        }
        return s.append(key(stroke.getKeyCode())).toString();
    }

    /** A key by the name written on it, in English: the user's language is Auri's to say. */
    private static String key(int code) {
        if ((code >= KeyEvent.VK_0 && code <= KeyEvent.VK_9) || (code >= KeyEvent.VK_A && code <= KeyEvent.VK_Z)) {
            return String.valueOf((char) code);
        }
        if (code >= KeyEvent.VK_F1 && code <= KeyEvent.VK_F12) {
            return "F" + (code - KeyEvent.VK_F1 + 1);
        }
        switch (code) {
            case KeyEvent.VK_ENTER:
                return "Enter";
            case KeyEvent.VK_ESCAPE:
                return "Escape";
            case KeyEvent.VK_SPACE:
                return "Space";
            case KeyEvent.VK_TAB:
                return "Tab";
            case KeyEvent.VK_BACK_SPACE:
                return "Backspace";
            case KeyEvent.VK_DELETE:
                return "Delete";
            case KeyEvent.VK_INSERT:
                return "Insert";
            case KeyEvent.VK_HOME:
                return "Home";
            case KeyEvent.VK_END:
                return "End";
            case KeyEvent.VK_PAGE_UP:
                return "Page Up";
            case KeyEvent.VK_PAGE_DOWN:
                return "Page Down";
            case KeyEvent.VK_UP:
                return "Up";
            case KeyEvent.VK_DOWN:
                return "Down";
            case KeyEvent.VK_LEFT:
                return "Left";
            case KeyEvent.VK_RIGHT:
                return "Right";
            case KeyEvent.VK_COMMA:
                return ",";
            case KeyEvent.VK_PERIOD:
                return ".";
            case KeyEvent.VK_SLASH:
                return "/";
            case KeyEvent.VK_BACK_SLASH:
                return "\\";
            case KeyEvent.VK_SEMICOLON:
                return ";";
            case KeyEvent.VK_EQUALS:
                return "=";
            case KeyEvent.VK_MINUS:
                return "-";
            case KeyEvent.VK_PLUS:
                return "+";
            case KeyEvent.VK_OPEN_BRACKET:
                return "[";
            case KeyEvent.VK_CLOSE_BRACKET:
                return "]";
            default:
                return KeyEvent.getKeyText(code);
        }
    }

    /** True for a description that is only the kind of content a text holds ("text/plain"), which Swing gives. */
    static boolean isContentType(String description) {
        int slash = description.indexOf('/');
        return slash > 0 && description.indexOf(' ') < 0 && description.length() < 64 && (description.startsWith("text/") || description.startsWith("application/"));
    }
}
