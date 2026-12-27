// The cells of a Swing table: where a cell is, what heads its column, and
// the cell at a row and a column. A JTable is asked itself (its cells are
// numbered row by row, in the order it shows its columns); another object
// that says it is a table, through what it offers the Java Accessibility API.
package auri.java.swing;

import auri.java.Link;
import auri.java.Ref;
import auri.java.Wire;

import java.awt.Component;
import java.awt.Container;

import javax.accessibility.Accessible;
import javax.accessibility.AccessibleContext;
import javax.accessibility.AccessibleExtendedTable;
import javax.accessibility.AccessibleTable;
import javax.swing.JTable;

final class Tables {
    private final Nodes nodes;

    Tables(Nodes nodes) {
        this.nodes = nodes;
    }

    /** The cell `node` is, or is inside of: whether there is one, then the cell, its table, and its place. */
    void cellOf(Node node, Wire.Out out) {
        // A cell of a JTable, or what is inside one.
        if (node.owner instanceof JTable && !node.whole()) {
            JTable table = (JTable) node.owner;
            int columns = table.getColumnCount();
            int index = node.ref.path[0];
            if (columns > 0 && index >= 0 && index / columns < table.getRowCount()) {
                Ref tableRef = new Ref(node.ref.id);
                found(out, tableRef.child(index), tableRef, index / columns, index % columns, "", Names.plain(table.getColumnName(index % columns)));
                return;
            }
        }
        // The component a cell is written in while it is edited.
        for (Container up = node.whole() ? node.owner.getParent() : null; up != null; up = up.getParent()) {
            if (up instanceof JTable) {
                JTable table = (JTable) up;
                int row = table.getEditingRow();
                int column = table.getEditingColumn();
                if (table.isEditing() && row >= 0 && column >= 0) {
                    Ref tableRef = nodes.of(table).ref;
                    found(out, tableRef.child(row * table.getColumnCount() + column), tableRef, row, column, "", Names.plain(table.getColumnName(column)));
                    return;
                }
                break;
            }
        }
        // An object of something else that says it is a table.
        Node cell = node;
        for (int levels = 0; cell != null && levels < 8; levels++) {
            Node holder = nodes.parent(cell);
            AccessibleTable table = holder == null || holder.context == null ? null : holder.context.getAccessibleTable();
            if (table instanceof AccessibleExtendedTable && cell.context != null && !(holder.component() instanceof JTable)) {
                int index = cell.context.getAccessibleIndexInParent();
                int row = ((AccessibleExtendedTable) table).getAccessibleRow(index);
                int column = ((AccessibleExtendedTable) table).getAccessibleColumn(index);
                if (row >= 0 && column >= 0) {
                    found(out, cell.ref, holder.ref, row, column, header(table.getAccessibleRowHeader(), row, 0), header(table.getAccessibleColumnHeader(), 0, column));
                    return;
                }
            }
            cell = holder;
        }
        out.bool(false);
    }

    private static void found(Wire.Out out, Ref cell, Ref table, int row, int column, String rowHeader, String columnHeader) {
        out.bool(true).object(cell).object(table).i32(row).i32(column).i32(1).i32(1).text(rowHeader).text(columnHeader);
    }

    private static String header(AccessibleTable headers, int row, int column) {
        try {
            Accessible header = headers == null ? null : headers.getAccessibleAt(row, column);
            AccessibleContext context = header == null ? null : header.getAccessibleContext();
            return Names.said(context);
        } catch (RuntimeException e) {
            return "";
        }
    }

    Ref cellAt(Node table, int row, int column) throws Link.Unsupported {
        if (table.component() instanceof JTable) {
            JTable swing = (JTable) table.component();
            if (row < 0 || column < 0 || row >= swing.getRowCount() || column >= swing.getColumnCount()) {
                return null;
            }
            return table.ref.child(row * swing.getColumnCount() + column);
        }
        AccessibleTable offered = table.context == null ? null : table.context.getAccessibleTable();
        if (offered == null) {
            throw new Link.Unsupported();
        }
        if (row < 0 || column < 0 || row >= offered.getAccessibleRowCount() || column >= offered.getAccessibleColumnCount()) {
            return null;
        }
        return nodes.refOf(offered.getAccessibleAt(row, column));
    }

    void size(Node table, Wire.Out out) throws Link.Unsupported {
        if (table.component() instanceof JTable) {
            JTable swing = (JTable) table.component();
            out.i32(swing.getRowCount()).i32(swing.getColumnCount());
            return;
        }
        AccessibleTable offered = table.context == null ? null : table.context.getAccessibleTable();
        if (offered == null) {
            throw new Link.Unsupported();
        }
        out.i32(Math.max(0, offered.getAccessibleRowCount())).i32(Math.max(0, offered.getAccessibleColumnCount()));
    }
}
