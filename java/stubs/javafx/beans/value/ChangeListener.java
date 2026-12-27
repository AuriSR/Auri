// A declaration of JavaFX, only as much of it as Auri's agent is compiled
// against: JavaFX is no part of a JDK. Never put into the archive; the
// program's own JavaFX is what runs.
package javafx.beans.value;

public interface ChangeListener<T> {
    void changed(ObservableValue<? extends T> observable, T oldValue, T newValue);
}
