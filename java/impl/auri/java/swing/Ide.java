// IDEs built on the IntelliJ platform draw their own components, and make
// them say what they are only while a screen reader is said to be there. On
// Linux the platform never finds one by itself; it is told here, through its
// own switch, which is the same one its settings offer.
package auri.java.swing;

import java.awt.Window;
import java.lang.reflect.Method;
import java.util.HashSet;
import java.util.Set;

final class Ide {
    private static final String SWITCH = "com.intellij.util.ui.accessibility.ScreenReader";

    private Ide() {
    }

    /** For a program that runs already. Does nothing in a program that is no such IDE. */
    static void readAloud() {
        Set<ClassLoader> tried = new HashSet<ClassLoader>();
        try {
            for (Window window : Window.getWindows()) {
                ClassLoader loader = window.getClass().getClassLoader();
                if (loader == null || !tried.add(loader)) {
                    continue;
                }
                try {
                    Class<?> reader = Class.forName(SWITCH, true, loader);
                    Method active = reader.getMethod("isActive");
                    if (!Boolean.TRUE.equals(active.invoke(null))) {
                        reader.getMethod("setActive", boolean.class).invoke(null, true);
                    }
                    return;
                } catch (ClassNotFoundException notThis) {
                    // Another window's may be the platform's.
                }
            }
        } catch (Throwable ignored) {
            // The program stays as it was.
        }
    }
}
