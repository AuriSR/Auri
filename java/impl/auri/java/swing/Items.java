// The item the user is on inside a Swing list, tree, table or tabbed pane:
// the one the keyboard leads, which is not always one that is selected
// (Control with an arrow moves without selecting).
package auri.java.swing;

import auri.java.Ref;

import java.awt.Component;

import javax.accessibility.Accessible;
import javax.accessibility.AccessibleSelection;
import javax.swing.JComboBox;
import javax.swing.JList;
import javax.swing.JTabbedPane;
import javax.swing.JTable;
import javax.swing.JTree;
import javax.swing.tree.TreePath;

final class Items {
    private final Nodes nodes;

    Items(Nodes nodes) {
        this.nodes = nodes;
    }

    /** The item the user is on in `container`; null when it has none. */
    Ref active(Node container) {
        Component c = container.component();
        if (c instanceof JList) {
            JList<?> list = (JList<?>) c;
            int size = list.getModel().getSize();
            int index = list.getLeadSelectionIndex();
            if (index < 0 || index >= size) {
                index = list.getSelectedIndex();
            }
            return index >= 0 && index < size ? container.ref.child(index) : null;
        }
        if (c instanceof JTree) {
            JTree tree = (JTree) c;
            TreePath path = tree.getLeadSelectionPath();
            if (path == null) {
                path = tree.getSelectionPath();
            }
            int[] place = Trees.placeOf(tree, path);
            return place == null ? null : new Ref(container.ref.id, place);
        }
        if (c instanceof JTable) {
            JTable table = (JTable) c;
            int rows = table.getRowCount();
            int columns = table.getColumnCount();
            int row = table.getSelectionModel().getLeadSelectionIndex();
            int column = table.getColumnModel().getSelectionModel().getLeadSelectionIndex();
            if (row < 0 || row >= rows) {
                row = table.getSelectedRow();
            }
            if (column < 0 || column >= columns) {
                column = Math.max(0, table.getSelectedColumn());
            }
            return row >= 0 && row < rows && column < columns ? container.ref.child(row * columns + column) : null;
        }
        if (c instanceof JTabbedPane) {
            int index = ((JTabbedPane) c).getSelectedIndex();
            return index >= 0 ? container.ref.child(index) : null;
        }
        if (c instanceof JComboBox) {
            // Its choice is its value; the items of its open list are told by the list.
            return null;
        }
        return selected(container);
    }

    /** The first object `container` says is selected in it. */
    Ref selected(Node container) {
        if (container.context == null) {
            return null;
        }
        AccessibleSelection selection = container.context.getAccessibleSelection();
        if (selection == null || selection.getAccessibleSelectionCount() <= 0) {
            return null;
        }
        Accessible first = selection.getAccessibleSelection(0);
        return nodes.refOf(first);
    }

    int selectionCount(Node container) {
        Component c = container.component();
        if (c instanceof JList) {
            return ((JList<?>) c).getSelectedIndices().length;
        }
        if (c instanceof JTree) {
            return ((JTree) c).getSelectionCount();
        }
        if (c instanceof JTable) {
            return ((JTable) c).getSelectedRowCount();
        }
        if (container.context == null) {
            return 0;
        }
        AccessibleSelection selection = container.context.getAccessibleSelection();
        return selection == null ? 0 : Math.max(0, selection.getAccessibleSelectionCount());
    }
}
