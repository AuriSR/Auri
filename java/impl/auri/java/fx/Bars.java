// The progress bars of the window in front: Auri is told as they fill, though
// the keyboard is elsewhere. JavaFX tells no one of them, so they are found
// in the window now and then, and looked at whenever the window was drawn anew.
package auri.java.fx;

import auri.java.Ask;
import auri.java.Wire;

import java.lang.ref.WeakReference;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.List;

import javafx.scene.Node;
import javafx.scene.Parent;
import javafx.scene.Scene;
import javafx.stage.Window;

final class Bars {
    /** Nodes looked at, at most, for the bars of a window. */
    private static final int MOST_LOOKED_AT = 20_000;
    /** Bars followed, at most. */
    private static final int MOST_BARS = 32;
    /** The bars of a window are found again after this long: a window gets new ones as it works. */
    private static final long FOUND_FOR_NANOS = 2_000_000_000L;

    private static final class Bar {
        final WeakReference<Node> node;
        int percent;

        Bar(Node node, int percent) {
            this.node = new WeakReference<Node>(node);
            this.percent = percent;
        }
    }

    private final Fx fx;
    private WeakReference<Window> of = new WeakReference<Window>(null);
    private long found;
    private List<Bar> bars = new ArrayList<Bar>();

    Bars(Fx fx) {
        this.fx = fx;
    }

    /** How full a bar is, of a hundred; -1 for one that does not say (it only shows that work goes on). */
    private static int percent(Node bar) {
        Double done = Attr.is(bar, "INDETERMINATE") ? null : Attr.real(bar, "VALUE");
        if (done == null || Double.isNaN(done.doubleValue()) || done.doubleValue() < 0) {
            return -1;
        }
        Double most = Attr.real(bar, "MAX_VALUE");
        double whole = most == null || most.doubleValue() <= 0 ? 1 : most.doubleValue();
        return (int) Math.rint(Math.min(1, done.doubleValue() / whole) * 100);
    }

    /** The window in front was drawn anew, or time passed: tell of the bars that filled. */
    void look(Window front) {
        if (front == null) {
            bars.clear();
            of = new WeakReference<Window>(null);
            return;
        }
        long now = System.nanoTime();
        if (of.get() != front || now - found > FOUND_FOR_NANOS) {
            find(front, now);
        }
        for (Bar bar : bars) {
            Node node = bar.node.get();
            if (node == null || node.getScene() == null) {
                continue;
            }
            int percent = percent(node);
            if (percent == bar.percent) {
                continue;
            }
            bar.percent = percent;
            if (percent >= 0 && Kinds.shown(node)) {
                fx.tell(Ask.PROGRESS, new Wire.Out().object(fx.tree.of(node).ref));
            }
        }
    }

    /** Find the bars of a window; one known keeps what was told of it. */
    private void find(Window front, long now) {
        List<Bar> before = of.get() == front ? bars : new ArrayList<Bar>();
        of = new WeakReference<Window>(front);
        found = now;
        List<Bar> next = new ArrayList<Bar>();
        Scene scene = front.getScene();
        Parent root = scene == null ? null : scene.getRoot();
        if (root != null) {
            ArrayDeque<Parent> open = new ArrayDeque<Parent>();
            open.add(root);
            int looked = 0;
            while (!open.isEmpty() && looked < MOST_LOOKED_AT && next.size() < MOST_BARS) {
                List<Node> below;
                try {
                    below = new ArrayList<Node>(open.poll().getChildrenUnmodifiable());
                } catch (RuntimeException changing) {
                    continue;
                }
                for (Node node : below) {
                    looked++;
                    if (node == null || !node.isVisible()) {
                        continue;
                    }
                    if ("PROGRESS_INDICATOR".equals(Attr.role(node))) {
                        if (next.size() < MOST_BARS) {
                            next.add(known(before, node));
                        }
                    } else if (node instanceof Parent) {
                        open.add((Parent) node);
                    }
                }
            }
        }
        bars = next;
    }

    private static Bar known(List<Bar> before, Node node) {
        for (Bar bar : before) {
            if (bar.node.get() == node) {
                return bar;
            }
        }
        // A bar found is told of from its next step on.
        return new Bar(node, percent(node));
    }
}
