// Which toolkits the program shows windows with, found without touching any
// of them: asking a toolkit whether it runs would start it, and a program
// without windows must stay one. Each toolkit runs a thread of a known name.
package auri.java;

import java.io.File;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;

public final class Toolkits {
    private Toolkits() {
    }

    /** Names a main class has in program after program. */
    private static final java.util.Set<String> SAYS_NOTHING = new java.util.HashSet<String>(
            java.util.Arrays.asList("main", "launcher", "launch", "bootstrap", "boot", "app", "application", "start", "starter", "startup", "gui", "ui"));

    /** The toolkits that run now: bits of {@link Agent#SWING} and {@link Agent#FX}. */
    public static int present() {
        ThreadGroup root = Thread.currentThread().getThreadGroup();
        while (root.getParent() != null) {
            root = root.getParent();
        }
        Thread[] threads = new Thread[root.activeCount() + 32];
        int n = root.enumerate(threads, true);
        int found = 0;
        for (int i = 0; i < n; i++) {
            String name = threads[i].getName();
            if (name == null) {
                continue;
            }
            if (name.startsWith("AWT-EventQueue-")) {
                found |= Agent.SWING;
            } else if (name.equals("JavaFX Application Thread")) {
                found |= Agent.FX;
            }
        }
        return found;
    }

    /** A name for the program: its own program's when it has one, else its main class or its archive. */
    public static String programName() {
        try {
            String comm = new String(Files.readAllBytes(new File("/proc/self/comm").toPath()), StandardCharsets.UTF_8).trim();
            if (!comm.isEmpty() && !comm.equals("java") && !comm.equals("javaw")) {
                return comm;
            }
        } catch (Throwable ignored) {
            // Named by what it runs, below.
        }
        String command = System.getProperty("sun.java.command", "").trim();
        int space = command.indexOf(' ');
        String main = space < 0 ? command : command.substring(0, space);
        if (main.endsWith(".jar")) {
            main = new File(main).getName();
            return main.substring(0, main.length() - 4);
        }
        return named(main);
    }

    /** A program by its main class: by the part before a name that says nothing ("com.intellij.idea.Main" is "idea"). */
    static String named(String main) {
        String[] parts = main.split("\\.");
        int last = parts.length - 1;
        while (last > 0 && SAYS_NOTHING.contains(parts[last].toLowerCase(java.util.Locale.ROOT))) {
            last--;
        }
        String name = parts[last];
        return name.isEmpty() ? "java" : name;
    }

    /**
     * Let the agent's loader find JavaFX where the program's own loader does not have it: in the loader of
     * the thread JavaFX runs on (a program that brings JavaFX in an archive of its own loads it so).
     */
    static void reachFx(ClassLoader ours) {
        try {
            Class.forName("javafx.application.Platform", false, ours);
            return;
        } catch (Throwable notThere) {
            // Looked for below.
        }
        try {
            ThreadGroup root = Thread.currentThread().getThreadGroup();
            while (root.getParent() != null) {
                root = root.getParent();
            }
            Thread[] threads = new Thread[root.activeCount() + 32];
            int n = root.enumerate(threads, true);
            for (int i = 0; i < n; i++) {
                if ("JavaFX Application Thread".equals(threads[i].getName())) {
                    ClassLoader theirs = threads[i].getContextClassLoader();
                    if (theirs != null) {
                        Class.forName("javafx.application.Platform", false, theirs);
                        ours.getClass().getMethod("toolkit", ClassLoader.class).invoke(ours, theirs);
                    }
                    return;
                }
            }
        } catch (Throwable unreachable) {
            // Not read: the program's other windows are.
        }
    }
}
