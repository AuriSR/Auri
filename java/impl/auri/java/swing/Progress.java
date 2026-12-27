// The progress bars of the window in front: Auri is told as they fill, though
// the keyboard is elsewhere, as it is told of the bars of other programs. A
// bar says nothing of itself to who does not listen to it, so the bars of a
// window are found when it opens and when something is put into it.
package auri.java.swing;

import auri.java.Ask;
import auri.java.Wire;

import java.awt.Component;
import java.awt.Container;
import java.awt.Window;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.WeakHashMap;

import javax.swing.JProgressBar;
import javax.swing.SwingUtilities;
import javax.swing.event.ChangeEvent;
import javax.swing.event.ChangeListener;

final class Progress implements ChangeListener {
    /** Components looked at, at most, for the bars of a window that opened. */
    private static final int MOST_IN_WINDOW = 20_000;
    /** Components looked at, at most, for the bars of what was put into a window. */
    private static final int MOST_ADDED = 400;
    /** A bar is told of no more often than this, but for when it is full. */
    private static final long APART_NANOS = 200_000_000L;

    private final Swing swing;
    /** The bars listened to, and when each was last told of. */
    private final WeakHashMap<JProgressBar, long[]> bars = new WeakHashMap<JProgressBar, long[]>();
    private boolean removed;

    Progress(Swing swing) {
        this.swing = swing;
    }

    /** A window opened: its bars are listened to. */
    void opened(Window window) {
        find(window, MOST_IN_WINDOW);
    }

    /** Something was put into a container that shows: its bars are listened to. */
    void added(Container into, Component added) {
        if (added instanceof JProgressBar) {
            listen((JProgressBar) added);
        } else if (added instanceof Container && into.isShowing()) {
            find((Container) added, MOST_ADDED);
        }
    }

    private void find(Container root, int most) {
        if (removed) {
            return;
        }
        ArrayDeque<Container> open = new ArrayDeque<Container>();
        open.add(root);
        int looked = 0;
        while (!open.isEmpty() && looked < most) {
            for (Component child : open.poll().getComponents()) {
                looked++;
                if (child instanceof JProgressBar) {
                    listen((JProgressBar) child);
                } else if (child instanceof Container) {
                    open.add((Container) child);
                }
            }
        }
    }

    private void listen(JProgressBar bar) {
        if (removed || bars.containsKey(bar)) {
            return;
        }
        bars.put(bar, new long[] {0L});
        bar.addChangeListener(this);
    }

    void remove() {
        removed = true;
        for (JProgressBar bar : new ArrayList<JProgressBar>(bars.keySet())) {
            try {
                bar.removeChangeListener(this);
            } catch (RuntimeException | LinkageError | AssertionError ignored) {
                // Gone with the program.
            }
        }
        bars.clear();
    }

    @Override
    public void stateChanged(ChangeEvent e) {
        if (removed || !(e.getSource() instanceof JProgressBar)) {
            return;
        }
        try {
            JProgressBar bar = (JProgressBar) e.getSource();
            long[] told = bars.get(bar);
            if (told == null || bar.isIndeterminate() || !bar.isShowing()) {
                return;
            }
            // Of the window in front only: what fills behind it is not the user's business now.
            Window front = swing.watch.front();
            Window own = SwingUtilities.getWindowAncestor(bar);
            if (front == null || own == null || (own != front && !SwingUtilities.isDescendingFrom(own, front) && own.getOwner() != front)) {
                return;
            }
            long now = System.nanoTime();
            boolean full = bar.getValue() >= bar.getMaximum();
            if (!full && told[0] != 0L && now - told[0] < APART_NANOS) {
                return;
            }
            told[0] = now;
            swing.tell(Ask.PROGRESS, new Wire.Out().object(swing.nodes.of(bar).ref));
        } catch (RuntimeException | LinkageError | AssertionError ignored) {
            // Not told.
        }
    }
}
