// A node of a Swing tree by its place: Auri names a node by the index of
// each object in the one above it, as the Java Accessibility API counts them
// (the root alone at the top when the tree shows it, else what is inside it).
package auri.java.swing;

import javax.swing.JTree;
import javax.swing.tree.TreeModel;
import javax.swing.tree.TreePath;

final class Trees {
    private Trees() {
    }

    /** The node at `place` below the tree; null when the tree has none there. */
    static TreePath pathOf(JTree tree, int[] place) {
        TreeModel model = tree.getModel();
        Object root = model == null ? null : model.getRoot();
        if (root == null || place.length == 0) {
            return null;
        }
        TreePath path = new TreePath(root);
        int from = 0;
        if (tree.isRootVisible()) {
            if (place[0] != 0) {
                return null;
            }
            from = 1;
        }
        for (int i = from; i < place.length; i++) {
            Object last = path.getLastPathComponent();
            if (place[i] < 0 || place[i] >= model.getChildCount(last)) {
                return null;
            }
            path = path.pathByAddingChild(model.getChild(last, place[i]));
        }
        return path;
    }

    /** The place of a node below the tree, as {@link #pathOf} reads it; null when it is not in the tree. */
    static int[] placeOf(JTree tree, TreePath path) {
        TreeModel model = tree.getModel();
        if (model == null || path == null) {
            return null;
        }
        Object[] nodes = path.getPath();
        boolean rootShown = tree.isRootVisible();
        if (nodes.length == 1 && !rootShown) {
            return null;
        }
        int[] place = new int[rootShown ? nodes.length : nodes.length - 1];
        int at = 0;
        if (rootShown) {
            place[at++] = 0;
        }
        for (int i = 1; i < nodes.length; i++) {
            int index = model.getIndexOfChild(nodes[i - 1], nodes[i]);
            if (index < 0) {
                return null;
            }
            place[at++] = index;
        }
        return place;
    }
}
