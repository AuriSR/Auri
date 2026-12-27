// One object of a JavaFX program, found: a window, a node of a scene, or a
// row or cell of a list, a tree or a table. Those show only the rows on the
// screen and use the same node for another row when the user moves on, so a
// row is named by its place in what holds it, and the node that shows it is
// asked for each time.
package auri.java.fx;

import auri.java.Ref;

import javafx.scene.Node;
import javafx.stage.Window;

final class Item {
    final Ref ref;
    /** The window, when the object is one. */
    final Window window;
    /** The node that shows the object; null for a window. */
    final Node node;
    /** The list, tree or table the object is a row or cell of; null for any other. */
    final Node holder;
    /** Its place in the holder: the row, or for a cell of a table the row times the columns plus the column. */
    final int index;

    Item(Ref ref, Window window) {
        this.ref = ref;
        this.window = window;
        this.node = null;
        this.holder = null;
        this.index = -1;
    }

    Item(Ref ref, Node node) {
        this.ref = ref;
        this.window = null;
        this.node = node;
        this.holder = null;
        this.index = -1;
    }

    Item(Ref ref, Node holder, int index, Node cell) {
        this.ref = ref;
        this.window = null;
        this.node = cell;
        this.holder = holder;
        this.index = index;
    }

    boolean isWindow() {
        return window != null;
    }

    boolean isPart() {
        return holder != null;
    }

    /** The name of the role JavaFX gives the object: "WINDOW" for a window. */
    String role() {
        return window != null ? "WINDOW" : Attr.role(node);
    }
}
