// A declaration of JavaFX, only as much of it as Auri's agent is compiled
// against: JavaFX is no part of a JDK. Never put into the archive; the
// program's own JavaFX is what runs.
package javafx.scene;

import javafx.geometry.Bounds;

public abstract class Node {
    public final Scene getScene() {
        return null;
    }

    public final Parent getParent() {
        return null;
    }

    public final boolean isVisible() {
        return false;
    }

    public final boolean isDisabled() {
        return false;
    }

    public final boolean isFocused() {
        return false;
    }

    public final boolean isFocusTraversable() {
        return false;
    }

    public final AccessibleRole getAccessibleRole() {
        return null;
    }

    public final String getAccessibleText() {
        return null;
    }

    public final String getAccessibleHelp() {
        return null;
    }

    public final String getAccessibleRoleDescription() {
        return null;
    }

    public Object queryAccessibleAttribute(AccessibleAttribute attribute, Object... parameters) {
        return null;
    }

    public void executeAccessibleAction(AccessibleAction action, Object... parameters) {
    }

    public final Bounds getBoundsInLocal() {
        return null;
    }

    public Bounds localToScreen(Bounds localBounds) {
        return null;
    }

    public void requestFocus() {
    }
}
