// One toolkit of the program, read for Auri: Swing with AWT, or JavaFX. A
// program may show windows with both at once; each answers for its own
// objects, on its own thread.
package auri.java;

import java.util.List;

public interface Bridge {
    /** Who is told what happens in the toolkit. */
    interface Teller {
        void tell(int what, Wire.Out body);
    }

    /** Which toolkit: {@link Agent#SWING} or {@link Agent#FX}. */
    int toolkit();

    /** True for an object of this toolkit's. */
    boolean has(Object object);

    /** Begin following the toolkit: what is so already is told at once. */
    void start() throws Exception;

    void stop();

    /** Answer a question about one object ({@link Ask}). */
    void answer(int what, Ref ref, Wire.In in, Wire.Out out) throws Exception;

    /** The windows on the screen, each as {@link Ask#WINDOWS} lists one; how many were written. */
    int windows(Wire.Out out) throws Exception;

    /** The windows on the screen. */
    List<Ref> topLevels() throws Exception;

    /** The object the keyboard is on; null when it is not in this toolkit's windows. */
    Ref focus() throws Exception;

    /** The window in front; null when none of this toolkit's is. */
    Ref activeWindow() throws Exception;

    /** Follow what happens to an object for one of Auri's purposes; null for nothing more. */
    void watch(int purpose, Ref ref) throws Exception;
}
