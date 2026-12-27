// A declaration of JavaFX, only as much of it as Auri's agent is compiled
// against: JavaFX is no part of a JDK. Never put into the archive; the
// program's own JavaFX is what runs.
package javafx.stage;

import javafx.beans.property.ReadOnlyBooleanProperty;
import javafx.beans.property.ReadOnlyObjectProperty;
import javafx.scene.Scene;

public class Window {
    protected Window() {
    }

    public final Scene getScene() {
        return null;
    }

    public final ReadOnlyObjectProperty<Scene> sceneProperty() {
        return null;
    }

    public final boolean isShowing() {
        return false;
    }

    public final boolean isFocused() {
        return false;
    }

    public final ReadOnlyBooleanProperty focusedProperty() {
        return null;
    }

    public final double getX() {
        return 0;
    }

    public final double getY() {
        return 0;
    }

    public final double getWidth() {
        return 0;
    }

    public final double getHeight() {
        return 0;
    }
}
