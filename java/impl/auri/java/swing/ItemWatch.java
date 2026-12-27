// What changes about an item of the list, tree or table the user is in,
// without the user moving: a node of a tree opened or closed, the value of
// a cell or of an item of a list another one. Swing says these of what
// holds the items; Auri is told them of the item itself.
package auri.java.swing;

import auri.java.Ask;
import auri.java.Ref;
import auri.java.Wire;

import java.awt.Component;

import javax.swing.JList;
import javax.swing.JTable;
import javax.swing.JTree;
import javax.swing.ListModel;
import javax.swing.event.ListDataEvent;
import javax.swing.event.ListDataListener;
import javax.swing.event.TableModelEvent;
import javax.swing.event.TableModelListener;
import javax.swing.event.TreeExpansionEvent;
import javax.swing.event.TreeExpansionListener;
import javax.swing.table.TableModel;

final class ItemWatch implements TreeExpansionListener, TableModelListener, ListDataListener {
    private final Swing swing;
    private final Node holder;
    private ListModel<?> listModel;
    private TableModel tableModel;

    ItemWatch(Swing swing, Node holder) {
        this.swing = swing;
        this.holder = holder;
    }

    void attach() {
        Component c = holder.component();
        if (c instanceof JTree) {
            ((JTree) c).addTreeExpansionListener(this);
        } else if (c instanceof JTable) {
            tableModel = ((JTable) c).getModel();
            if (tableModel != null) {
                tableModel.addTableModelListener(this);
            }
        } else if (c instanceof JList) {
            listModel = ((JList<?>) c).getModel();
            if (listModel != null) {
                listModel.addListDataListener(this);
            }
        }
    }

    void detach() {
        Component c = holder.component();
        if (c instanceof JTree) {
            ((JTree) c).removeTreeExpansionListener(this);
        }
        if (tableModel != null) {
            tableModel.removeTableModelListener(this);
            tableModel = null;
        }
        if (listModel != null) {
            listModel.removeListDataListener(this);
            listModel = null;
        }
    }

    private void changed(Ref item) {
        if (item != null) {
            swing.tell(Ask.CHANGED, new Wire.Out().object(item));
        }
    }

    private void opened(TreeExpansionEvent e) {
        try {
            int[] place = Trees.placeOf((JTree) holder.component(), e.getPath());
            if (place != null) {
                changed(new Ref(holder.ref.id, place));
            }
        } catch (RuntimeException | LinkageError | AssertionError ignored) {
            // Not told.
        }
    }

    @Override
    public void treeExpanded(TreeExpansionEvent e) {
        opened(e);
    }

    @Override
    public void treeCollapsed(TreeExpansionEvent e) {
        opened(e);
    }

    /** The cell the user is on may be one of those that changed. */
    @Override
    public void tableChanged(TableModelEvent e) {
        try {
            if (e.getType() != TableModelEvent.UPDATE || e.getFirstRow() == TableModelEvent.HEADER_ROW) {
                return;
            }
            JTable table = (JTable) holder.component();
            int row = table.getSelectionModel().getLeadSelectionIndex();
            if (row < 0 || row >= table.getRowCount()) {
                return;
            }
            int inModel = table.convertRowIndexToModel(row);
            if (inModel >= e.getFirstRow() && inModel <= e.getLastRow()) {
                changed(swing.items.active(holder));
            }
        } catch (RuntimeException | LinkageError | AssertionError ignored) {
            // Not told.
        }
    }

    @Override
    public void contentsChanged(ListDataEvent e) {
        try {
            int index = ((JList<?>) holder.component()).getLeadSelectionIndex();
            if (index >= e.getIndex0() && index <= e.getIndex1()) {
                changed(swing.items.active(holder));
            }
        } catch (RuntimeException | LinkageError | AssertionError ignored) {
            // Not told.
        }
    }

    @Override
    public void intervalAdded(ListDataEvent e) {
        // The user's item is as it was.
    }

    @Override
    public void intervalRemoved(ListDataEvent e) {
        // What is chosen then is told by the list's selection.
    }
}
