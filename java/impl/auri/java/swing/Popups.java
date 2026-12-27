// The list a program shows beside a text while the user writes in it:
// completions of code, suggestions of a search field. The keyboard stays in
// the text, and the arrows move the choice in the list; Auri is told the
// item chosen, as something that happens to the text the keyboard is on.
package auri.java.swing;

import auri.java.Ask;
import auri.java.Kind;
import auri.java.Ref;
import auri.java.Wire;

import java.awt.AWTEvent;
import java.awt.Component;
import java.awt.Container;
import java.awt.EventQueue;
import java.awt.KeyboardFocusManager;
import java.awt.Toolkit;
import java.awt.Window;
import java.awt.event.AWTEventListener;
import java.awt.event.ComponentEvent;
import java.awt.event.ContainerEvent;
import java.awt.event.WindowEvent;
import java.util.ArrayDeque;

import javax.swing.JComboBox;
import javax.swing.JLayeredPane;
import javax.swing.JList;
import javax.swing.JPopupMenu;
import javax.swing.SwingUtilities;
import javax.swing.event.ListSelectionEvent;
import javax.swing.event.ListSelectionListener;
import javax.swing.text.JTextComponent;

final class Popups implements AWTEventListener, ListSelectionListener {
    /** Components looked at, at most, for the list of a popup. */
    private static final int MOST_LOOKED_AT = 200;

    private final Swing swing;
    private boolean installed;
    private JList<?> list;
    private int told = -1;
    private Object toldValue;
    /** The list took the keyboard from the text it was shown beside. */
    private boolean took;
    /** When the user last wrote in the text the keyboard is on. */
    private long typedAt;
    /** How long after something was written a list that takes the keyboard is one of completions for it. */
    private static final long TYPED_NS = 2_000_000_000L;
    private boolean coming;

    Popups(Swing swing) {
        this.swing = swing;
    }

    void install() {
        if (installed) {
            return;
        }
        try {
            Toolkit.getDefaultToolkit().addAWTEventListener(this, AWTEvent.WINDOW_EVENT_MASK | AWTEvent.COMPONENT_EVENT_MASK | AWTEvent.CONTAINER_EVENT_MASK);
            installed = true;
        } catch (RuntimeException | LinkageError | AssertionError notAllowed) {
            // Without the lists.
        }
    }

    void remove() {
        if (!installed) {
            return;
        }
        installed = false;
        try {
            Toolkit.getDefaultToolkit().removeAWTEventListener(this);
        } catch (RuntimeException | LinkageError | AssertionError ignored) {
            // Gone with the program.
        }
        leave();
    }

    private void leave() {
        if (list != null) {
            list.removeListSelectionListener(this);
            list = null;
        }
        told = -1;
        toldValue = null;
        took = false;
    }

    /** The user wrote in the text the keyboard is on. */
    void typed() {
        typedAt = System.nanoTime();
    }

    @Override
    public void eventDispatched(final AWTEvent event) {
        // A program may put its windows together on a thread of its own: looked at on Swing's.
        if (!EventQueue.isDispatchThread()) {
            if (event.getID() == ContainerEvent.COMPONENT_ADDED || event.getID() == WindowEvent.WINDOW_OPENED) {
                try {
                    EventQueue.invokeLater(new Runnable() {
                        @Override
                        public void run() {
                            if (installed) {
                                eventDispatched(event);
                            }
                        }
                    });
                } catch (RuntimeException | LinkageError ignored) {
                    // Not looked at.
                }
            }
            return;
        }
        try {
            int id = event.getID();
            Object source = event.getSource();
            if (source instanceof Window && (id == WindowEvent.WINDOW_OPENED || id == ComponentEvent.COMPONENT_SHOWN)) {
                swing.progress.opened((Window) source);
                shown((Window) source);
                return;
            }
            if (source instanceof Container && id == ContainerEvent.COMPONENT_ADDED) {
                swing.progress.added((Container) source, ((ContainerEvent) event).getChild());
            }
            if (source instanceof JLayeredPane && id == ContainerEvent.COMPONENT_ADDED) {
                // A popup drawn inside the window it belongs to.
                Component added = ((ContainerEvent) event).getChild();
                if (added instanceof Container && JLayeredPane.getLayer((javax.swing.JComponent) source) == 0
                        && JLayeredPane.POPUP_LAYER.equals(Integer.valueOf(((JLayeredPane) source).getLayer(added)))) {
                    shown((Container) added);
                }
            } else if (list != null && (id == WindowEvent.WINDOW_CLOSED || id == ComponentEvent.COMPONENT_HIDDEN) && !list.isShowing()) {
                leave();
            }
        } catch (RuntimeException | LinkageError | AssertionError ignored) {
            // Not followed.
        }
    }

    /** Something appeared: followed when it is a list beside the text the keyboard is on. */
    private void shown(Container popup) {
        Component owner = KeyboardFocusManager.getCurrentKeyboardFocusManager().getFocusOwner();
        if (!written(owner) || SwingUtilities.isDescendingFrom(owner, popup)) {
            return;
        }
        if (popup instanceof Window && ((Window) popup).isFocused()) {
            return;
        }
        JList<?> found = find(popup);
        if (found == null || found == list) {
            return;
        }
        // The list of a combo box is the box's own, told with the box.
        if (SwingUtilities.getAncestorOfClass(JComboBox.class, owner) != null) {
            JPopupMenu menu = (JPopupMenu) SwingUtilities.getAncestorOfClass(JPopupMenu.class, found);
            if (menu != null && menu.getInvoker() instanceof JComboBox) {
                return;
            }
        }
        leave();
        list = found;
        list.addListSelectionListener(this);
        chosen();
    }

    /**
     * True for a list that took the keyboard from the text it was opened beside, in a window of its own that
     * is no frame and no dialog: an IDE gives its completions the keyboard while a screen reader is there,
     * and sends what is typed on to the text. The user stays in the text, and is told the choice there.
     */
    boolean beside(Component owner, Component text) {
        if (!(owner instanceof JList) || text == null || !written(text)) {
            return false;
        }
        Window window = SwingUtilities.getWindowAncestor(owner);
        if (window == null || window instanceof java.awt.Frame || window instanceof java.awt.Dialog
                || SwingUtilities.isDescendingFrom(text, window) || !text.isShowing()) {
            return false;
        }
        // Any list may take the keyboard in such a window (recent files, a chooser of actions): it is one of
        // completions where it was shown beside the text already, or comes as the user writes.
        if (owner != list && System.nanoTime() - typedAt > TYPED_NS) {
            return false;
        }
        if (owner != list) {
            leave();
            list = (JList<?>) owner;
            list.addListSelectionListener(this);
        }
        took = true;
        chosen();
        return true;
    }

    /** True for a text the user writes in: Swing's own, or a component of a program's own that offers its text (a code editor). */
    private boolean written(Component owner) {
        if (owner instanceof JTextComponent) {
            return true;
        }
        if (owner == null) {
            return false;
        }
        Node node = swing.nodes.of(owner);
        int role = Roles.of(node);
        return Kind.isText(role) && Texts.has(node, role);
    }

    private static JList<?> find(Container root) {
        ArrayDeque<Container> open = new ArrayDeque<Container>();
        open.add(root);
        int looked = 0;
        while (!open.isEmpty() && looked < MOST_LOOKED_AT) {
            for (Component child : open.poll().getComponents()) {
                looked++;
                if (child instanceof JList) {
                    return (JList<?>) child;
                }
                if (child instanceof Container) {
                    open.add((Container) child);
                }
            }
        }
        return null;
    }

    @Override
    public void valueChanged(ListSelectionEvent e) {
        chosen();
    }

    /** Told once for all that Swing says of one move, with the choice as it is when Swing has said it. */
    private void chosen() {
        if (coming) {
            return;
        }
        coming = true;
        EventQueue.invokeLater(new Runnable() {
            @Override
            public void run() {
                coming = false;
                tell();
            }
        });
    }

    private void tell() {
        JList<?> shown = list;
        if (shown == null) {
            return;
        }
        try {
            if (!shown.isShowing()) {
                leave();
                return;
            }
            Component owner = KeyboardFocusManager.getCurrentKeyboardFocusManager().getFocusOwner();
            int index = shown.getSelectedIndex();
            if (!(written(owner) || (took && owner == shown)) || index < 0 || index >= shown.getModel().getSize()) {
                return;
            }
            // A list filled anew as the user writes has another word at the same place.
            Object value = shown.getModel().getElementAt(index);
            if (index == told && (value == null ? toldValue == null : value.equals(toldValue))) {
                return;
            }
            Ref text = swing.watch.focus();
            if (text == null) {
                return;
            }
            told = index;
            toldValue = value;
            swing.tell(Ask.ACTIVE_DESCENDANT, new Wire.Out().object(text).object(swing.nodes.of(shown).ref.child(index)));
        } catch (RuntimeException | LinkageError | AssertionError ignored) {
            // Not told.
        }
    }
}
