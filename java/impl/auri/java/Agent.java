// Auri in a Java program: started by auri.agent.Loader, it waits (asleep
// nearly always) until the program has windows of a toolkit it reads and
// Auri is there, then connects and answers Auri's questions until either
// goes. A program without windows (a build tool, a server) never has more of
// Auri than one sleeping thread.
package auri.java;

import java.io.File;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

public final class Agent {
    /** Toolkits the program shows windows with, as bits of the greeting. */
    public static final int SWING = 1;
    public static final int FX = 2;

    private static final long FIRST_WAIT_MS = 250;
    private static final long LONGEST_WAIT_MS = 3000;
    private static final long WAIT_WITH_WINDOWS_MS = 1000;

    private static volatile boolean stopped;
    /** Where Auri said it is, when it gave the library to a running program. */
    private static volatile String given;
    private static volatile Link link;
    private static Thread waiting;

    private Agent() {
    }

    public static synchronized Object start(String arguments) {
        stopped = false;
        given = arguments;
        try {
            // IDEs of the IntelliJ platform ask this when they start: whether a screen reader is there.
            if (System.getProperty("ide.support.screen.readers.enabled") == null) {
                System.setProperty("ide.support.screen.readers.enabled", "true");
            }
        } catch (RuntimeException notAllowed) {
            // Switched when its windows are there.
        }
        waiting = thread("Auri Java", new Runnable() {
            @Override
            public void run() {
                run0();
            }
        });
        waiting.start();
        return Agent.class;
    }

    /** Auri gave the same library again: it may be another Auri, at another port. */
    public static synchronized void update(String arguments) {
        given = arguments;
        Link current = link;
        if (current != null && !sameAuri(arguments)) {
            current.close();
        }
        // Woken from its wait only: while it serves a connection, an interruption would stay with it and
        // end what it does next.
        if (waiting != null && link == null) {
            waiting.interrupt();
        }
    }

    public static synchronized void stop() {
        stopped = true;
        Link current = link;
        if (current != null) {
            current.close();
        }
        // Woken from its wait only: while it serves a connection, an interruption would stay with it and
        // end what it does next.
        if (waiting != null && link == null) {
            waiting.interrupt();
        }
    }

    private static final boolean NOTED = "1".equals(System.getenv("AURI_JAVA_NOTES"));

    /**
     * A failure of the agent's own, written to the program's error output when AURI_JAVA_NOTES=1 asks for it: the
     * agent says nothing there otherwise, since the output is the program's.
     */
    public static void note(String where, Throwable failure) {
        if (NOTED) {
            System.err.println("auri-java: " + where + ": " + failure);
            failure.printStackTrace();
        }
    }

    /** A thread of Auri's: of no group of the program's, and never one that keeps the program running. */
    public static Thread thread(String name, Runnable body) {
        ThreadGroup root = Thread.currentThread().getThreadGroup();
        while (root.getParent() != null) {
            root = root.getParent();
        }
        Thread thread = new Thread(root, body, name);
        thread.setDaemon(true);
        thread.setContextClassLoader(Agent.class.getClassLoader());
        return thread;
    }

    private static String connected;
    private static final long LIVED_NS = 5_000_000_000L;

    private static boolean sameAuri(String arguments) {
        int[] port = new int[1];
        String token = place(arguments, port);
        return token != null && (port[0] + ":" + token).equals(connected);
    }

    private static void run0() {
        long wait = FIRST_WAIT_MS;
        while (!stopped) {
            boolean windows = false;
            try {
                int toolkits = Toolkits.present();
                windows = toolkits != 0;
                if (windows && connect(toolkits)) {
                    wait = FIRST_WAIT_MS;
                    continue;
                }
            } catch (Throwable ignored) {
                // Tried again after the wait.
            }
            try {
                Thread.sleep(wait);
            } catch (InterruptedException woken) {
                wait = FIRST_WAIT_MS;
                continue;
            }
            // A program that shows windows looks for Auri often (one look at a file): the user who starts
            // Auri beside it is not kept waiting. One without windows has nothing to be read, and looks seldom.
            wait = Math.min(wait * 2, windows ? WAIT_WITH_WINDOWS_MS : LONGEST_WAIT_MS);
        }
    }

    /** Connect where Auri said it is, or where its file says; serve until the connection ends. */
    private static boolean connect(int toolkits) {
        int[] port = new int[1];
        String token = place(given, port);
        Link opened = token == null ? null : Link.open(port[0], token, hello(toolkits), named(given));
        if (opened == null) {
            // The secret in the file is the bridge's own: the process is named by what it says of itself.
            token = fromFile(port);
            opened = token == null ? null : Link.open(port[0], token, hello(toolkits), 0);
        }
        if (opened == null) {
            return false;
        }
        synchronized (Agent.class) {
            if (stopped) {
                opened.close();
                return false;
            }
            link = opened;
            connected = port[0] + ":" + token;
        }
        Thread.interrupted();
        long since = System.nanoTime();
        Session session = new Session(opened, toolkits);
        try {
            opened.serve(session);
        } finally {
            session.end();
            synchronized (Agent.class) {
                link = null;
                connected = null;
            }
        }
        // A connection that ended as soon as it began is no reason to try again at once.
        return System.nanoTime() - since > LIVED_NS;
    }

    /** The port and the secret in what Auri gave ("port=..;token=.."). */
    private static String place(String arguments, int[] port) {
        if (arguments == null) {
            return null;
        }
        String token = null;
        port[0] = 0;
        try {
            for (String part : arguments.split(";")) {
                if (part.startsWith("port=")) {
                    port[0] = Integer.parseInt(part.substring(5));
                } else if (part.startsWith("token=")) {
                    token = part.substring(6);
                }
            }
        } catch (Exception e) {
            return null;
        }
        return port[0] > 0 && token != null && !token.isEmpty() ? token : null;
    }

    private static final Pattern PORT = Pattern.compile("\"port\"\\s*:\\s*(\\d+)");
    private static final Pattern TOKEN = Pattern.compile("\"token\"\\s*:\\s*\"([0-9a-f]+)\"");

    /** The port and the secret in Auri's file, which only the user can read. */
    private static String fromFile(int[] port) {
        try {
            File file = infoFile();
            if (file == null || !file.isFile() || file.length() > 4096) {
                return null;
            }
            String text = new String(Files.readAllBytes(file.toPath()), StandardCharsets.UTF_8);
            Matcher p = PORT.matcher(text);
            Matcher t = TOKEN.matcher(text);
            if (!p.find() || !t.find()) {
                return null;
            }
            // Only the user's own file, in a directory of the user's own: another user's names another's port.
            Object uid = Files.getAttribute(Paths.get("/proc/self"), "unix:uid");
            java.nio.file.Path path = file.toPath();
            if (!uid.equals(Files.getAttribute(path, "unix:uid", java.nio.file.LinkOption.NOFOLLOW_LINKS))
                    || !uid.equals(Files.getAttribute(path.toAbsolutePath().getParent(), "unix:uid"))) {
                return null;
            }
            port[0] = Integer.parseInt(p.group(1));
            return port[0] > 0 && port[0] < 65536 ? t.group(1) : null;
        } catch (Throwable e) {
            return null;
        }
    }

    private static File infoFile() {
        String named = System.getenv("AURI_JAVA_INFO");
        if (named != null && !named.isEmpty()) {
            return new File(named);
        }
        String runtime = System.getenv("XDG_RUNTIME_DIR");
        if (runtime == null || runtime.isEmpty()) {
            try {
                runtime = "/run/user/" + Files.getAttribute(Paths.get("/proc/self"), "unix:uid");
            } catch (Throwable e) {
                return null;
            }
        }
        return new File(new File(runtime, "auri"), "java.json");
    }

    private static byte[] hello(int toolkits) {
        Wire.Out out = new Wire.Out();
        out.u8(Link.VERSION).i32(pid()).u8(toolkits);
        out.text(System.getProperty("java.version", ""));
        out.text(Toolkits.programName());
        return out.bytes();
    }

    /** The process, as the system Auri runs on numbers it where Auri said so, else as the program sees itself. */
    private static int pid() {
        int named = named(given);
        if (named > 0) {
            return named;
        }
        try {
            return Integer.parseInt(new File("/proc/self").getCanonicalFile().getName());
        } catch (Throwable e) {
            return 0;
        }
    }

    /** The number Auri gave the process in its options; 0 when it gave none. */
    private static int named(String arguments) {
        if (arguments != null) {
            for (String part : arguments.split(";")) {
                if (part.startsWith("pid=")) {
                    try {
                        return Integer.parseInt(part.substring(4));
                    } catch (NumberFormatException e) {
                        return 0;
                    }
                }
            }
        }
        return 0;
    }
}
