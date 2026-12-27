// Auri's way into a Java program: what its library asks for when it is given
// to a Java virtual machine, at its start or while it runs, as a Java agent
// (auri.agent.Entry) or by Auri's own small library of machine code
// (java/native), which needs nothing of the program's Java but the virtual
// machine itself.
//
// This class is all of Auri that the program's own class loader ever holds,
// so it is all that can never be replaced while the program runs. It is kept
// to one thing: it loads the classes that read the program (the "impl/" part
// of the library) with a loader of its own, and when a newer library is
// given to a program that already runs an older one, it stops the old and
// starts the new. What it asks of those classes is fixed for good:
// auri.java.Agent.start(String), update(String), stop(). Nothing here names
// a class a small Java runtime may lack.
package auri.agent;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.InputStream;
import java.lang.reflect.Method;
import java.util.Enumeration;
import java.util.HashMap;
import java.util.Map;
import java.util.jar.JarEntry;
import java.util.jar.JarFile;

public final class Loader {
    private static final String PREFIX = "impl/";
    private static final String AGENT = "auri.java.Agent";

    /** The library that reads the program now: its path, size and time. */
    private static String stamp;
    private static Class<?> agent;

    private Loader() {
    }

    /**
     * Read the program for the Auri the arguments name ("port=..;token=..;pid=..;jar=.."). Never throws: a
     * program is not disturbed by what goes wrong here.
     */
    public static synchronized void start(String arguments) {
        try {
            File jar = library(arguments);
            if (jar == null) {
                return;
            }
            String given = jar.getAbsolutePath() + ":" + jar.length() + ":" + jar.lastModified();
            if (agent != null && given.equals(stamp)) {
                agent.getMethod("update", String.class).invoke(null, arguments);
                return;
            }
            if (agent != null) {
                try {
                    agent.getMethod("stop").invoke(null);
                } catch (Throwable ignored) {
                    // The old one is left as it is; the new one is started all the same.
                }
                agent = null;
            }
            stopOthers();
            ClassLoader loader = new Implementation(classes(jar), Loader.class.getClassLoader());
            Class<?> loaded = loader.loadClass(AGENT);
            Method start = loaded.getMethod("start", String.class);
            start.invoke(null, arguments);
            agent = loaded;
            stamp = given;
        } catch (Throwable ignored) {
            // Nothing is read; the program goes on as if Auri were not there.
        }
    }

    /**
     * An agent that another copy of this class started (the library was given once as a Java agent and once by
     * Auri's own library, or Auri was replaced by a newer one while the program ran) is stopped: one reads the
     * program. It is known by its thread, whose loader is one of this class's kind.
     */
    private static void stopOthers() {
        try {
            ThreadGroup root = Thread.currentThread().getThreadGroup();
            while (root.getParent() != null) {
                root = root.getParent();
            }
            Thread[] threads = new Thread[root.activeCount() + 32];
            int n = root.enumerate(threads, true);
            for (int i = 0; i < n; i++) {
                ClassLoader loader = threads[i].getContextClassLoader();
                if (loader == null || !loader.getClass().getName().equals(Implementation.class.getName()) || loader.getClass() == Implementation.class) {
                    continue;
                }
                try {
                    loader.loadClass(AGENT).getMethod("stop").invoke(null);
                } catch (Throwable ignored) {
                    // Left as it is.
                }
            }
        } catch (Throwable ignored) {
            // None found.
        }
    }

    /** The library the arguments name ("jar=..."), or the one this class came from. */
    private static File library(String arguments) throws Exception {
        if (arguments != null) {
            for (String part : arguments.split(";")) {
                if (part.startsWith("jar=")) {
                    return new File(part.substring(4));
                }
            }
        }
        java.security.CodeSource source = Loader.class.getProtectionDomain().getCodeSource();
        return source == null ? null : new File(source.getLocation().toURI());
    }

    /** Every class of the part that reads the program, by its name. */
    private static Map<String, byte[]> classes(File jar) throws Exception {
        Map<String, byte[]> classes = new HashMap<String, byte[]>();
        JarFile file = new JarFile(jar);
        try {
            Enumeration<JarEntry> entries = file.entries();
            while (entries.hasMoreElements()) {
                JarEntry entry = entries.nextElement();
                String name = entry.getName();
                if (!name.startsWith(PREFIX) || !name.endsWith(".class")) {
                    continue;
                }
                InputStream in = file.getInputStream(entry);
                try {
                    ByteArrayOutputStream bytes = new ByteArrayOutputStream();
                    byte[] buffer = new byte[8192];
                    for (int n = in.read(buffer); n > 0; n = in.read(buffer)) {
                        bytes.write(buffer, 0, n);
                    }
                    String className = name.substring(PREFIX.length(), name.length() - ".class".length()).replace('/', '.');
                    classes.put(className, bytes.toByteArray());
                } finally {
                    in.close();
                }
            }
        } finally {
            file.close();
        }
        return classes;
    }

    /**
     * Loads Auri's classes from the bytes read at its start (the file may be
     * replaced while the program runs), and everything else as the program
     * does. Classes of a toolkit the program loaded with a loader of its own
     * (JavaFX in a program that brings it so) are asked of that loader, once
     * it is known.
     */
    public static final class Implementation extends ClassLoader {
        private final Map<String, byte[]> classes;
        private volatile ClassLoader toolkit;

        Implementation(Map<String, byte[]> classes, ClassLoader parent) {
            super(parent);
            this.classes = classes;
        }

        /** The loader that has the classes of a toolkit the program's own loader does not have. */
        public void toolkit(ClassLoader loader) {
            this.toolkit = loader;
        }

        @Override
        protected Class<?> loadClass(String name, boolean resolve) throws ClassNotFoundException {
            synchronized (getClassLoadingLock(name)) {
                Class<?> loaded = findLoadedClass(name);
                if (loaded == null) {
                    byte[] bytes = classes.get(name);
                    if (bytes != null) {
                        loaded = defineClass(name, bytes, 0, bytes.length, Loader.class.getProtectionDomain());
                    }
                }
                if (loaded == null) {
                    ClassLoader other = toolkit;
                    if (other != null && (name.startsWith("javafx.") || name.startsWith("com.sun.javafx.") || name.startsWith("com.sun.glass."))) {
                        try {
                            loaded = other.loadClass(name);
                        } catch (ClassNotFoundException ignored) {
                            // Asked of the program's own loader below.
                        }
                    }
                }
                if (loaded == null) {
                    return super.loadClass(name, resolve);
                }
                if (resolve) {
                    resolveClass(loaded);
                }
                return loaded;
            }
        }
    }
}
