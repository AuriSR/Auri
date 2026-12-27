// What the Java virtual machine calls when Auri's library is given to it as
// a Java agent: at the program's start (-javaagent) or while it runs. Apart
// from the class that does the work, so that a Java runtime without the part
// that knows Java agents (a small runtime a program brings) never has to
// find the classes named here.
package auri.agent;

import java.lang.instrument.Instrumentation;

public final class Entry {
    private Entry() {
    }

    public static void premain(String arguments, Instrumentation instrumentation) {
        Loader.start(arguments);
    }

    public static void agentmain(String arguments, Instrumentation instrumentation) {
        Loader.start(arguments);
    }
}
