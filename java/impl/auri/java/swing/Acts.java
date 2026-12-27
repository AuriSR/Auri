// What Auri does to a Swing object for the user: presses it, gives it the
// keyboard, brings it into view, opens its menu. What may open a window is
// never done inside Auri's own question: a dialog that waits for the user
// would hold the answer for as long as it is open. It is left for Swing to
// do next, and the question is answered at once.
package auri.java.swing;

import java.awt.Component;
import java.awt.EventQueue;
import java.awt.Rectangle;

import javax.accessibility.AccessibleAction;
import javax.swing.AbstractButton;
import javax.swing.JComponent;
import javax.swing.JList;
import javax.swing.JPopupMenu;
import javax.swing.JTabbedPane;
import javax.swing.JTable;
import javax.swing.JTree;
import javax.swing.tree.TreePath;

final class Acts {
    private Acts() {
    }

    static boolean activate(final Node node) {
        final Component c = node.component();
        if (c != null && !c.isEnabled()) {
            return false;
        }
        if (c instanceof AbstractButton) {
            EventQueue.invokeLater(new Runnable() {
                @Override
                public void run() {
                    ((AbstractButton) c).doClick();
                }
            });
            return true;
        }
        if (!node.whole() && choose(node)) {
            return true;
        }
        final AccessibleAction action = node.context == null ? null : node.context.getAccessibleAction();
        if (action == null || action.getAccessibleActionCount() <= 0) {
            return false;
        }
        EventQueue.invokeLater(new Runnable() {
            @Override
            public void run() {
                try {
                    action.doAccessibleAction(0);
                } catch (RuntimeException ignored) {
                    // The program's own failure.
                }
            }
        });
        return true;
    }

    /** Make an item the one chosen in what holds it: an item of a list, a node of a tree, a cell, a tab. */
    private static boolean choose(Node node) {
        int[] path = node.ref.path;
        int last = path[path.length - 1];
        Component owner = node.owner;
        if (owner instanceof JTabbedPane && path.length == 1 && last < ((JTabbedPane) owner).getTabCount()) {
            if (!((JTabbedPane) owner).isEnabledAt(last)) {
                return false;
            }
            ((JTabbedPane) owner).setSelectedIndex(last);
            return true;
        }
        if (owner instanceof JList && path.length == 1) {
            ((JList<?>) owner).setSelectedIndex(last);
            ((JList<?>) owner).ensureIndexIsVisible(last);
            return true;
        }
        if (owner instanceof JTree) {
            TreePath treePath = Trees.pathOf((JTree) owner, path);
            if (treePath == null) {
                return false;
            }
            ((JTree) owner).setSelectionPath(treePath);
            ((JTree) owner).scrollPathToVisible(treePath);
            return true;
        }
        if (owner instanceof JTable && path.length == 1) {
            JTable table = (JTable) owner;
            int columns = table.getColumnCount();
            if (columns <= 0 || last / columns >= table.getRowCount()) {
                return false;
            }
            table.changeSelection(last / columns, last % columns, false, false);
            return true;
        }
        return false;
    }

    static boolean grabFocus(Node node) {
        if (!node.whole()) {
            if (!choose(node)) {
                return false;
            }
            return node.owner.requestFocusInWindow() || node.owner.isFocusOwner();
        }
        Component c = node.owner;
        if (!c.isShowing() || !c.isEnabled() || !c.isFocusable()) {
            return false;
        }
        c.requestFocus();
        return true;
    }

    static void scrollIntoView(Node node) {
        if (!node.whole()) {
            int[] path = node.ref.path;
            int last = path[path.length - 1];
            if (node.owner instanceof JList && path.length == 1) {
                ((JList<?>) node.owner).ensureIndexIsVisible(last);
            } else if (node.owner instanceof JTree) {
                TreePath treePath = Trees.pathOf((JTree) node.owner, path);
                if (treePath != null) {
                    ((JTree) node.owner).scrollPathToVisible(treePath);
                }
            } else if (node.owner instanceof JTable && path.length == 1) {
                JTable table = (JTable) node.owner;
                int columns = table.getColumnCount();
                if (columns > 0) {
                    table.scrollRectToVisible(table.getCellRect(last / columns, last % columns, true));
                }
            }
            return;
        }
        if (node.owner instanceof JComponent) {
            JComponent c = (JComponent) node.owner;
            c.scrollRectToVisible(new Rectangle(0, 0, c.getWidth(), c.getHeight()));
        }
    }

    /** Open the menu the object itself brings; false when it brings none. */
    static boolean contextMenu(Node node) {
        final Component c = node.owner;
        if (!(c instanceof JComponent) || !c.isShowing()) {
            return false;
        }
        final JPopupMenu menu = ((JComponent) c).getComponentPopupMenu();
        if (menu == null) {
            return false;
        }
        EventQueue.invokeLater(new Runnable() {
            @Override
            public void run() {
                if (c.isShowing()) {
                    menu.show(c, Math.min(c.getWidth() / 2, 24), Math.min(c.getHeight() / 2, 24));
                }
            }
        });
        return true;
    }
}
