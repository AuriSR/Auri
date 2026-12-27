// A Swing window with the views that hold many items (a list, a tree, a
// table, tabs) and a text to write in, for Auri's end-to-end tests of Java
// programs (e2e/run_java.sh).
import java.awt.BorderLayout;
import java.awt.Dimension;

import javax.swing.JFrame;
import javax.swing.JLabel;
import javax.swing.JList;
import javax.swing.JPanel;
import javax.swing.JProgressBar;
import javax.swing.JScrollPane;
import javax.swing.JTabbedPane;
import javax.swing.JTable;
import javax.swing.JTextArea;
import javax.swing.JTree;
import javax.swing.ListSelectionModel;
import javax.swing.SwingUtilities;
import javax.swing.table.DefaultTableModel;
import javax.swing.tree.DefaultMutableTreeNode;

public final class SwingViews {
    public static void main(String[] args) {
        SwingUtilities.invokeLater(SwingViews::show);
    }

    private static void show() {
        JFrame frame = new JFrame("Swing Views");
        frame.setDefaultCloseOperation(JFrame.EXIT_ON_CLOSE);
        JTabbedPane tabs = new JTabbedPane();

        JList<String> list = new JList<String>(new String[] {"Apple", "Banana", "Cherry", "Damson"});
        list.setSelectionMode(ListSelectionModel.MULTIPLE_INTERVAL_SELECTION);
        list.setSelectedIndex(0);
        JPanel fruit = new JPanel(new BorderLayout());
        fruit.add(new JLabel("Fruit"), BorderLayout.NORTH);
        fruit.add(new JScrollPane(list), BorderLayout.CENTER);
        tabs.addTab("List", fruit);

        DefaultMutableTreeNode root = new DefaultMutableTreeNode("Projects");
        DefaultMutableTreeNode auri = new DefaultMutableTreeNode("Auri");
        auri.add(new DefaultMutableTreeNode("README"));
        auri.add(new DefaultMutableTreeNode("Cargo.toml"));
        DefaultMutableTreeNode docs = new DefaultMutableTreeNode("docs");
        docs.add(new DefaultMutableTreeNode("guide.md"));
        auri.add(docs);
        root.add(auri);
        root.add(new DefaultMutableTreeNode("Notes"));
        JTree tree = new JTree(root);
        tree.setSelectionRow(0);
        tabs.addTab("Tree", new JScrollPane(tree));

        DefaultTableModel model = new DefaultTableModel(new Object[][] {{"Ada", 36, Boolean.TRUE}, {"Grace", 45, Boolean.FALSE}, {"Linus", 28, Boolean.TRUE}},
                new Object[] {"Name", "Age", "Member"}) {
            @Override
            public Class<?> getColumnClass(int column) {
                return column == 2 ? Boolean.class : column == 1 ? Integer.class : String.class;
            }
        };
        JTable table = new JTable(model);
        table.setCellSelectionEnabled(true);
        table.changeSelection(0, 0, false, false);
        tabs.addTab("Table", new JScrollPane(table));

        JTextArea text = new JTextArea("First line\nSecond line has more words\n\nLast line", 6, 30);
        JPanel writing = new JPanel(new BorderLayout());
        writing.add(new JLabel("Notes"), BorderLayout.NORTH);
        writing.add(new JScrollPane(text), BorderLayout.CENTER);
        JProgressBar progress = new JProgressBar(0, 100);
        progress.setValue(25);
        writing.add(progress, BorderLayout.SOUTH);
        tabs.addTab("Text", writing);

        frame.getContentPane().add(tabs);
        frame.setPreferredSize(new Dimension(420, 320));
        frame.pack();
        frame.setLocation(40, 40);
        frame.setVisible(true);
        tabs.requestFocusInWindow();
    }
}
