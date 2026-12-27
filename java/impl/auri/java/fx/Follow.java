// What happens in a JavaFX program, told to Auri: the window in front, the
// object the keyboard is on, and what changes about it. JavaFX has nothing on
// Linux that tells a screen reader, so the agent looks itself: when JavaFX
// says the keyboard moved, and whenever a window was drawn anew, which is
// when something a user could see has changed. A slow look besides catches
// what neither tells, and is all there is on a JavaFX too old to say when it
// draws.
package auri.java.fx;

import auri.java.Agent;
import auri.java.Ask;
import auri.java.Ref;
import auri.java.Wire;

import java.lang.reflect.Method;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.WeakHashMap;
import java.util.concurrent.atomic.AtomicBoolean;

import javafx.application.Platform;
import javafx.beans.value.ChangeListener;
import javafx.beans.value.ObservableValue;
import javafx.scene.Node;
import javafx.scene.Scene;
import javafx.stage.PopupWindow;
import javafx.stage.Stage;
import javafx.stage.Window;

final class Follow {
    /** How often the looking thread wakes. */
    private static final long TICK_MS = 50;
    /** A look every so many ticks while JavaFX says when it draws; and while no window of the program is in front. */
    private static final int SLOW_TICKS = 5;
    private static final int IDLE_TICKS = 20;

    /** What was hung on one window, to be taken off again. */
    private static final class Hung {
        Scene scene;
        boolean drawn;
    }

    /** A window drawn anew is looked at no more often than this: a program that moves something draws at every frame. */
    private static final long BETWEEN_LOOKS_NS = 40_000_000L;

    private final Fx fx;
    private final Map<Window, Hung> windows = new WeakHashMap<Window, Hung>();
    private final AtomicBoolean pending = new AtomicBoolean();
    private final Runnable looking = new Runnable() {
        @Override
        public void run() {
            pending.set(false);
            look();
        }
    };
    /** What a scene runs when it was drawn anew. */
    private final Runnable drawnAnew = new Runnable() {
        @Override
        public void run() {
            if (System.nanoTime() - looked < BETWEEN_LOOKS_NS) {
                owed = true;
                return;
            }
            look();
        }
    };
    private long looked;
    private volatile boolean owed;
    private final boolean[] passed = new boolean[4];
    private final ChangeListener<Object> moved = new ChangeListener<Object>() {
        @Override
        public void changed(ObservableValue<? extends Object> observable, Object before, Object now) {
            soon();
        }
    };
    private final Method addDrawn = drawnMethod("addPostLayoutPulseListener");
    private final Method removeDrawn = drawnMethod("removePostLayoutPulseListener");

    private volatile boolean stopped = true;
    /** No window of the program is in front: there is little to look at. */
    private volatile boolean idle = true;
    /** Nothing but looking tells what changes where the user is. */
    private volatile boolean blind;
    private volatile Thread ticker;
    private Window front;
    private Ref on;
    private Watched focused;
    private final Watched[] asked = new Watched[4];
    private final Bars bars;

    Follow(Fx fx) {
        this.fx = fx;
        this.bars = new Bars(fx);
    }

    private static Method drawnMethod(String name) {
        try {
            return Scene.class.getMethod(name, Runnable.class);
        } catch (NoSuchMethodException | RuntimeException older) {
            return null;
        }
    }

    /** On JavaFX's thread. */
    void install() {
        stopped = false;
        look();
        ticker = Agent.thread("Auri JavaFX", new Runnable() {
            @Override
            public void run() {
                int ticks = 0;
                while (!stopped) {
                    int every = idle ? IDLE_TICKS : (blind ? 1 : SLOW_TICKS);
                    // With no window in front there is nothing to wake often for.
                    boolean resting = idle && !owed;
                    try {
                        Thread.sleep(resting ? (long) TICK_MS * every : TICK_MS);
                    } catch (InterruptedException ended) {
                        return;
                    }
                    ticks++;
                    if (owed || resting || ticks % every == 0) {
                        owed = false;
                        soon();
                    }
                }
            }
        });
        ticker.start();
    }

    /** From any thread: nothing more is looked at. JavaFX may have ended, and then runs nothing that is sent to it. */
    void halt() {
        stopped = true;
        Thread ticking = ticker;
        if (ticking != null) {
            ticking.interrupt();
        }
    }

    /** On JavaFX's thread. */
    void remove() {
        stopped = true;
        if (ticker != null) {
            ticker.interrupt();
            ticker = null;
        }
        for (Map.Entry<Window, Hung> entry : new ArrayList<Map.Entry<Window, Hung>>(windows.entrySet())) {
            Window window = entry.getKey();
            if (window != null) {
                unhang(window, entry.getValue());
            }
        }
        windows.clear();
        focused = null;
        java.util.Arrays.fill(asked, null);
        front = null;
        on = null;
    }

    /** Look once JavaFX has finished what it is doing; one look for however many reasons. */
    private void soon() {
        if (stopped || !pending.compareAndSet(false, true)) {
            return;
        }
        try {
            Platform.runLater(looking);
        } catch (RuntimeException ended) {
            // JavaFX has ended.
            pending.set(false);
        }
    }

    private void hang(Window window) {
        Hung hung = windows.get(window);
        if (hung == null) {
            hung = new Hung();
            windows.put(window, hung);
            window.focusedProperty().addListener(moved);
            window.sceneProperty().addListener(moved);
        }
        Scene scene = window.getScene();
        if (scene != hung.scene) {
            unhang(hung);
            hung.scene = scene;
            if (scene != null) {
                scene.focusOwnerProperty().addListener(moved);
                if (addDrawn != null) {
                    try {
                        addDrawn.invoke(scene, drawnAnew);
                        hung.drawn = true;
                    } catch (Exception | LinkageError refused) {
                        hung.drawn = false;
                    }
                }
            }
        }
    }

    private void unhang(Hung hung) {
        Scene scene = hung.scene;
        if (scene == null) {
            return;
        }
        scene.focusOwnerProperty().removeListener(moved);
        if (hung.drawn && removeDrawn != null) {
            try {
                removeDrawn.invoke(scene, drawnAnew);
            } catch (Exception | LinkageError ignored) {
                // Gone with its scene.
            }
        }
        hung.scene = null;
        hung.drawn = false;
    }

    private void unhang(Window window, Hung hung) {
        unhang(hung);
        window.focusedProperty().removeListener(moved);
        window.sceneProperty().removeListener(moved);
    }

    /** The window of the program the keyboard is in; null when it is in none. */
    Window front() {
        for (Window window : fx.shown()) {
            if (window.isFocused() && !(window instanceof PopupWindow)) {
                return window;
            }
        }
        return null;
    }

    /** The object the user is on, by where the keyboard is. */
    Item target(Window window) {
        Node inMenu = fx.reads.menuChoice(window);
        if (inMenu != null) {
            return fx.tree.exposed(inMenu);
        }
        Scene scene = window.getScene();
        Node owner = scene == null ? null : scene.getFocusOwner();
        if (owner == null || owner.getScene() == null) {
            return null;
        }
        Item item = fx.tree.exposed(owner);
        // The keyboard is on a tab pane for the tab that is chosen in it.
        if (item != null && !item.isWindow() && item.role().equals("TAB_PANE")) {
            Node tab = Attr.node(item.node, "FOCUS_ITEM");
            if (tab != null && tab.getScene() != null) {
                return fx.tree.of(tab);
            }
        }
        return item;
    }

    /** The object the user is on, as Auri was last told. */
    Ref on() {
        return on;
    }

    /** True for the object the user is on: the one the keyboard is on, or the row chosen in it. */
    boolean isOn(Ref ref) {
        if (on == null) {
            return false;
        }
        if (ref.equals(on)) {
            return true;
        }
        return focused != null && ref.path.length == 1 && ref.id == on.id && on.path.length == 0 && ref.equals(focused.active());
    }

    /** Look at the program and tell what differs. On JavaFX's thread. */
    void look() {
        if (stopped) {
            return;
        }
        looked = System.nanoTime();
        try {
            List<Window> shown = fx.shown();
            boolean drawn = addDrawn != null;
            for (Window window : shown) {
                hang(window);
                Hung hung = windows.get(window);
                drawn &= hung == null || hung.scene == null || hung.drawn;
            }
            // A window that is shown no more is let go, with all that is in it.
            if (windows.size() > shown.size()) {
                for (Map.Entry<Window, Hung> entry : new ArrayList<Map.Entry<Window, Hung>>(windows.entrySet())) {
                    Window window = entry.getKey();
                    if (window != null && !shown.contains(window)) {
                        unhang(window, entry.getValue());
                        windows.remove(window);
                    }
                }
            }
            Window now = front();
            if (now != front) {
                // A panel of JavaFX inside a window of Swing is no window of its own.
                if (front != null && front instanceof Stage) {
                    fx.tell(Ask.WINDOW_DEACTIVATED, new Wire.Out().object(fx.tree.of(front).ref));
                }
                front = now;
                if (now instanceof Stage) {
                    fx.tell(Ask.WINDOW_ACTIVATED, new Wire.Out().object(fx.tree.of(now).ref));
                }
            }
            Item target = now == null ? null : target(now);
            Ref ref = target == null ? null : target.ref;
            if (ref == null ? on != null : !ref.equals(on)) {
                Ref before = on;
                on = ref;
                // A row is followed with what holds it.
                focused = target == null ? null : new Watched(fx, target.isPart() ? fx.tree.of(target.holder) : target);
                if (ref != null) {
                    fx.tell(Ask.FOCUSED, new Wire.Out().object(ref));
                } else if (before != null && now == null) {
                    fx.tell(Ask.FOCUS_LOST, new Wire.Out().object(before));
                }
            } else if (focused != null) {
                focused.look(true);
            }
            for (int i = 0; i < asked.length; i++) {
                Watched other = asked[i];
                if (other == null) {
                    continue;
                }
                if (other.item.node != null && other.item.node.getScene() == null) {
                    // Gone with its window.
                    asked[i] = null;
                } else if (focused != null && focused.item.ref.equals(other.item.ref)) {
                    // Told once, by the one that follows where the keyboard is.
                    passed[i] = true;
                } else if (passed[i]) {
                    // The keyboard left it: followed again from what it is now.
                    passed[i] = false;
                    asked[i] = new Watched(fx, other.item);
                } else {
                    other.look(false);
                }
            }
            bars.look(now);
            idle = now == null;
            blind = !drawn || (focused != null && focused.ownText());
        } catch (RuntimeException | LinkageError | AssertionError unseen) {
            // Looked at again soon.
            Agent.note("looking at JavaFX", unseen);
        }
    }

    /**
     * Auri asked for what happens to `item` (null: to nothing more than what the keyboard is on), for one of the
     * things it follows an object for: each has a place of its own here.
     */
    void ask(int purpose, Item item) {
        if (purpose < 0 || purpose >= asked.length) {
            return;
        }
        Item whole = item != null && item.isPart() ? fx.tree.of(item.holder) : item;
        if (whole != null && asked[purpose] != null && asked[purpose].item.ref.equals(whole.ref)) {
            return;
        }
        asked[purpose] = null;
        passed[purpose] = false;
        if (whole == null || whole.isWindow()) {
            return;
        }
        for (Watched other : asked) {
            if (other != null && other.item.ref.equals(whole.ref)) {
                return;
            }
        }
        asked[purpose] = new Watched(fx, whole);
    }
}
