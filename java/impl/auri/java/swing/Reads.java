// What Auri reads of a Swing program beyond one object: an object as flat
// review and object navigation walk it, the first object of a role in a
// window, what a dialog says besides its controls, the object at a point.
// Every search is bounded.
package auri.java.swing;

import auri.java.Kind;
import auri.java.Ref;
import auri.java.Wire;

import java.awt.Component;
import java.awt.Container;
import java.awt.Point;
import java.awt.Rectangle;
import java.awt.Window;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.List;

import javax.accessibility.Accessible;
import javax.accessibility.AccessibleComponent;
import javax.accessibility.AccessibleRole;
import javax.swing.JLabel;
import javax.swing.JOptionPane;
import javax.swing.JScrollPane;
import javax.swing.JViewport;
import javax.swing.SwingUtilities;
import javax.swing.text.JTextComponent;

final class Reads {
    /** Characters read of one text, at most, for what a window or a dialog says. */
    private static final int MOST_READ_OF_ONE = 8000;
    /** Objects looked at, at most, in one search. */
    private static final int MOST_LOOKED_AT = 400;
    /** The longest text gathered from a dialog or an alert. */
    private static final int MOST_GATHERED = 2000;

    private final Swing swing;

    Reads(Swing swing) {
        this.swing = swing;
    }

    void outline(Node node, int most, Wire.Out out) {
        int role = Roles.of(node);
        out.object(node.ref);
        out.u8(role);
        out.i64(swing.states(node, role));
        String name = Names.said(node.context);
        out.text(name);
        Rectangle area = Geometry.inWindow(node);
        out.bool(area != null);
        out.rect(area);
        List<Ref> children = swing.nodes.children(node, 0, most);
        int total = swing.nodes.childCount(node);
        out.i32(total);
        out.u16(children.size());
        for (Ref child : children) {
            out.object(child);
        }
        Component c = node.component();
        boolean clips = c instanceof JViewport || c instanceof JScrollPane || c instanceof JTextComponent;
        out.u8((Texts.has(node, role) ? 1 : 0) | (clips ? 2 : 0));
        Ref labelled = null;
        if (c instanceof JLabel && ((JLabel) c).getLabelFor() != null) {
            labelled = swing.nodes.of(((JLabel) c).getLabelFor()).ref;
        }
        out.object(labelled);
        Snap.value(node, role, out);
    }

    /** The first object of `role` inside `root` that is on the screen, breadth first. */
    Ref findRole(Node root, int role) {
        ArrayDeque<Node> open = new ArrayDeque<Node>();
        open.add(root);
        int looked = 0;
        while (!open.isEmpty() && looked < MOST_LOOKED_AT) {
            Node node = open.poll();
            looked++;
            int found = Roles.of(node);
            if (node != root && found == role && (Roles.states(node, found) & Kind.SHOWING) != 0) {
                return node.ref;
            }
            // What a list, a tree or a table holds is not gone through: it may be very much.
            if (found == Kind.LIST || found == Kind.TREE || found == Kind.TABLE) {
                continue;
            }
            for (Ref child : swing.nodes.children(node, 0, 64)) {
                try {
                    open.add(swing.nodes.resolve(child));
                } catch (Exception ignored) {
                    // Gone meanwhile.
                }
            }
        }
        return null;
    }

    /** What an object shows inside itself, as one text: for an alert, whose message is in its content. */
    String contentText(Node node) {
        StringBuilder text = new StringBuilder();
        Component c = node.component();
        if (c instanceof Container) {
            gather((Container) c, text, true);
        } else {
            String said = Names.said(node.context);
            text.append(said.isEmpty() ? Names.ofModel(node) : said);
        }
        return text.toString();
    }

    /**
     * What a dialog says besides its controls. In Swing a label is rarely tied to the field it stands
     * before, so a dialog's labels cannot be told from its message in general; they are its message where
     * the dialog is a message: one made by JOptionPane, or one that has nothing to fill in or choose from.
     */
    String dialogText(Node node) {
        Component c = node.component();
        if (!(c instanceof Container)) {
            return "";
        }
        StringBuilder text = new StringBuilder();
        JOptionPane pane = find((Container) c, JOptionPane.class, MOST_LOOKED_AT);
        if (pane != null) {
            gather(pane, text, false);
        } else if (isMessage((Container) c)) {
            gather((Container) c, text, false);
        }
        return text.toString();
    }

    private static <T> T find(Container root, Class<T> kind, int most) {
        ArrayDeque<Container> open = new ArrayDeque<Container>();
        open.add(root);
        int looked = 0;
        while (!open.isEmpty() && looked < most) {
            Container container = open.poll();
            for (Component child : container.getComponents()) {
                looked++;
                if (kind.isInstance(child)) {
                    return kind.cast(child);
                }
                if (child instanceof Container) {
                    open.add((Container) child);
                }
            }
        }
        return null;
    }

    /** True for a dialog that only tells something: labels, texts that cannot be written in, and buttons. */
    private static boolean isMessage(Container root) {
        ArrayDeque<Container> open = new ArrayDeque<Container>();
        open.add(root);
        int looked = 0;
        boolean says = false;
        int boxes = 0;
        while (!open.isEmpty()) {
            Container container = open.poll();
            for (Component child : container.getComponents()) {
                if (!child.isVisible()) {
                    continue;
                }
                if (++looked > MOST_LOOKED_AT) {
                    return false;
                }
                if (child instanceof JTextComponent) {
                    if (((JTextComponent) child).isEditable()) {
                        return false;
                    }
                    says = true;
                } else if (child instanceof JLabel) {
                    says = true;
                } else if (child instanceof javax.swing.JList || child instanceof javax.swing.JTree || child instanceof javax.swing.JTable
                        || child instanceof javax.swing.JComboBox || child instanceof javax.swing.JSpinner || child instanceof javax.swing.JSlider
                        || (child instanceof javax.swing.JToggleButton && !(child instanceof javax.swing.JCheckBox))
                        || child instanceof javax.swing.JTabbedPane) {
                    // A check box does not make a message a form: "don't show this again" stands under many.
                    return false;
                } else if (child instanceof javax.swing.JCheckBox) {
                    // One box under the words; more of them are options to choose from.
                    if (++boxes > 1) {
                        return false;
                    }
                } else if (child instanceof Container) {
                    open.add((Container) child);
                }
            }
        }
        return says;
    }

    /** The texts of the labels and of the texts that cannot be written in, in the order they are laid out. */
    private static void gather(Container root, StringBuilder text, boolean buttons) {
        List<Component> open = new ArrayList<Component>();
        open.add(root);
        int looked = 0;
        // Depth first, so that what is read follows the order of the components.
        while (!open.isEmpty() && looked < MOST_LOOKED_AT && text.length() < MOST_GATHERED) {
            Component c = open.remove(open.size() - 1);
            looked++;
            if (!c.isVisible()) {
                continue;
            }
            String said = "";
            if (c instanceof JLabel) {
                JLabel label = (JLabel) c;
                // A label that names a field is said with the field.
                if (label.getLabelFor() == null) {
                    said = Names.plain(label.getText());
                }
            } else if (c instanceof JTextComponent) {
                JTextComponent field = (JTextComponent) c;
                if (!field.isEditable() && !(field instanceof javax.swing.JPasswordField)) {
                    // No more of a long text than is said: what the document holds, without its markup.
                    try {
                        javax.swing.text.Document held = field.getDocument();
                        said = Names.plain(held.getText(0, Math.min(held.getLength(), MOST_READ_OF_ONE)));
                    } catch (Exception ignored) {
                        // Not read.
                    }
                }
            } else if (buttons && c instanceof javax.swing.AbstractButton) {
                said = Names.plain(((javax.swing.AbstractButton) c).getText());
            } else if (c instanceof Container) {
                Component[] inside = ((Container) c).getComponents();
                for (int i = inside.length - 1; i >= 0; i--) {
                    open.add(inside[i]);
                }
            }
            if (!said.isEmpty()) {
                if (text.length() > 0) {
                    text.append(' ');
                }
                text.append(said);
            }
        }
        if (text.length() > MOST_GATHERED) {
            text.setLength(MOST_GATHERED);
        }
    }

    /** The deepest object inside `root` at a point of its window. */
    Ref objectAt(Node root, int x, int y) {
        Window window = Geometry.windowOf(root.owner);
        if (window == null) {
            return null;
        }
        Point inWindow = Geometry.fromWindow(window, x, y);
        if (inWindow == null) {
            return null;
        }
        Component deepest = SwingUtilities.getDeepestComponentAt(window, inWindow.x, inWindow.y);
        if (deepest == null) {
            return null;
        }
        // The nearest component up from there that offers something.
        while (deepest != null && !(deepest instanceof Accessible)) {
            deepest = deepest.getParent();
        }
        if (deepest == null || !SwingUtilities.isDescendingFrom(deepest, root.owner)) {
            return null;
        }
        Node found = swing.nodes.of(deepest);
        // An item of a list, a node of a tree, a cell of a table.
        try {
            AccessibleComponent part = found.context == null ? null : found.context.getAccessibleComponent();
            AccessibleRole role = found.context == null ? null : found.context.getAccessibleRole();
            if (part != null && (role == AccessibleRole.LIST || role == AccessibleRole.TREE || role == AccessibleRole.TABLE || role == AccessibleRole.PAGE_TAB_LIST)) {
                Point local = SwingUtilities.convertPoint(window, inWindow, deepest);
                Accessible item = part.getAccessibleAt(local);
                Ref ref = item == null || item == deepest ? null : swing.nodes.refOf(item);
                if (ref != null) {
                    return ref;
                }
            }
        } catch (RuntimeException ignored) {
            // The component itself.
        }
        return found.ref;
    }

    /** The program's windows that are on the screen: each, its title, where it is, and whether it is in front. */
    int windows(Wire.Out out) {
        List<Window> shown = new ArrayList<Window>();
        for (Window window : Window.getWindows()) {
            if (window.isShowing()) {
                shown.add(window);
            }
        }
        Window front = swing.watch.front();
        for (Window window : shown) {
            Node node = swing.nodes.of(window);
            out.object(node.ref);
            out.text(Names.said(node.context));
            Point at = Geometry.windowOnScreen(window);
            double scale = Geometry.scale(window);
            out.rect(new Rectangle(at == null ? 0 : at.x, at == null ? 0 : at.y, (int) Math.round(window.getWidth() * scale), (int) Math.round(window.getHeight() * scale)));
            out.bool(window == front);
        }
        return shown.size();
    }
}
