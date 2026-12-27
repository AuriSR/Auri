// A declaration of JavaFX, only as much of it as Auri's agent is compiled
// against: JavaFX is no part of a JDK. Never put into the archive; the
// program's own JavaFX is what runs.
package javafx.scene;

import javafx.beans.property.ReadOnlyObjectProperty;
import javafx.stage.Window;

public class Scene {
    public final Parent getRoot() {
        return null;
    }

    public final Node getFocusOwner() {
        return null;
    }

    public final ReadOnlyObjectProperty<Node> focusOwnerProperty() {
        return null;
    }

    public final Window getWindow() {
        return null;
    }
}
