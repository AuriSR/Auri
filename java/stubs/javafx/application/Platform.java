// A declaration of JavaFX, only as much of it as Auri's agent is compiled
// against: JavaFX is no part of a JDK. Never put into the archive; the
// program's own JavaFX is what runs.
package javafx.application;

public final class Platform {
    private Platform() {
    }

    public static void runLater(Runnable runnable) {
    }

    public static boolean isFxApplicationThread() {
        return false;
    }
}
