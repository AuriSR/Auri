// A declaration of JavaFX, only as much of it as Auri's agent is compiled
// against: JavaFX is no part of a JDK. Never put into the archive; the
// program's own JavaFX is what runs.
package javafx.stage;

import javafx.scene.Node;

public abstract class PopupWindow extends Window {
    public final Window getOwnerWindow() {
        return null;
    }

    public final Node getOwnerNode() {
        return null;
    }
}
