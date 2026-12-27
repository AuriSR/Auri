// A declaration of JavaFX, only as much of it as Auri's agent is compiled
// against: JavaFX is no part of a JDK. Never put into the archive; the
// program's own JavaFX is what runs.
package javafx.collections;

public interface ListChangeListener<E> {
    abstract class Change<E> {
    }

    void onChanged(Change<? extends E> change);
}
