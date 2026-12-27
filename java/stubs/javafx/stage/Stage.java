// A declaration of JavaFX, only as much of it as Auri's agent is compiled
// against: JavaFX is no part of a JDK. Never put into the archive; the
// program's own JavaFX is what runs.
package javafx.stage;

public class Stage extends Window {
    public final String getTitle() {
        return null;
    }

    public final Window getOwner() {
        return null;
    }
}
