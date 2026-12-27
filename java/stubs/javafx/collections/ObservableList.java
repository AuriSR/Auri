// A declaration of JavaFX, only as much of it as Auri's agent is compiled
// against: JavaFX is no part of a JDK. Never put into the archive; the
// program's own JavaFX is what runs.
package javafx.collections;

import java.util.List;

public interface ObservableList<E> extends List<E> {
    void addListener(ListChangeListener<? super E> listener);

    void removeListener(ListChangeListener<? super E> listener);
}
