// Following a Swing program for Auri: which window is in front, where the
// keyboard is, which item of an open menu is chosen. All of it on Swing's
// own thread; Auri is told and never waited for.
//
// Swing's menus never take the keyboard: while one is open the keyboard
// stays where it was (or goes to the window's root pane), and the menus say
// which item is chosen. That item is told as where the keyboard is, and
// when the menus close, the place the keyboard really is, again.
package auri.java.swing;

import auri.java.Ask;
import auri.java.Ref;
import auri.java.Wire;

import java.awt.Component;
import java.awt.KeyboardFocusManager;
import java.awt.Window;
import java.beans.PropertyChangeEvent;
import java.beans.PropertyChangeListener;

import javax.swing.JComboBox;
import javax.swing.JPopupMenu;
import javax.swing.JRootPane;
import javax.swing.JTabbedPane;
import javax.swing.JTable;
import javax.swing.MenuElement;
import javax.swing.MenuSelectionManager;
import javax.swing.event.ChangeEvent;
import javax.swing.event.ChangeListener;
import javax.swing.plaf.basic.ComboPopup;
import javax.swing.text.JTextComponent;

final class Watch implements PropertyChangeListener, ChangeListener {
    private final Swing swing;
    private KeyboardFocusManager manager;
    private MenuSelectionManager menus;
    private boolean installed;

    /** What follows the object the keyboard is on, and the one Auri asked for besides. */
    private Tracked focused;
    private final Tracked[] asked = new Tracked[4];
    /** What Auri asked to follow for each purpose, also while the keyboard is on it and its listener is the keyboard's. */
    private final Node[] wanted = new Node[4];
    /** What Auri was last told the keyboard is on. */
    private Ref told;
    private Window front;
    private boolean menuOpen;

    Watch(Swing swing) {
        this.swing = swing;
    }

    void install() {
        if (installed) {
            return;
        }
        installed = true;
        manager = KeyboardFocusManager.getCurrentKeyboardFocusManager();
        manager.addPropertyChangeListener("focusOwner", this);
        manager.addPropertyChangeListener("activeWindow", this);
        menus = MenuSelectionManager.defaultManager();
        menus.addChangeListener(this);
        // What is so already, when Auri comes to a program that runs.
        Window active = manager.getActiveWindow();
        if (active != null) {
            activated(active);
            Component owner = manager.getFocusOwner();
            if (owner != null) {
                focus(owner, false);
            }
        }
    }

    void remove() {
        if (!installed) {
            return;
        }
        installed = false;
        manager.removePropertyChangeListener("focusOwner", this);
        manager.removePropertyChangeListener("activeWindow", this);
        menus.removeChangeListener(this);
        if (focused != null) {
            focused.detach();
            focused = null;
        }
        for (int i = 0; i < asked.length; i++) {
            if (asked[i] != null) {
                asked[i].detach();
                asked[i] = null;
            }
        }
        java.util.Arrays.fill(wanted, null);
        told = null;
        front = null;
    }

    @Override
    public void propertyChange(PropertyChangeEvent e) {
        try {
            if ("activeWindow".equals(e.getPropertyName())) {
                Object now = e.getNewValue();
                if (now instanceof Window) {
                    activated((Window) now);
                } else {
                    if (front != null) {
                        swing.tell(Ask.WINDOW_DEACTIVATED, new Wire.Out().object(swing.nodes.of(front).ref));
                        front = null;
                    }
                    // The keyboard left the program: nothing of it is followed until it comes back.
                    if (told != null) {
                        swing.tell(Ask.FOCUS_LOST, new Wire.Out().object(told));
                        told = null;
                    }
                    follow(null);
                }
            } else if ("focusOwner".equals(e.getPropertyName())) {
                Object now = e.getNewValue();
                if (now instanceof Component) {
                    focus((Component) now, false);
                } else if (told != null && manager.getActiveWindow() == null) {
                    // The keyboard left the program.
                    swing.tell(Ask.FOCUS_LOST, new Wire.Out().object(told));
                    told = null;
                    follow(null);
                }
            }
        } catch (RuntimeException | LinkageError | AssertionError ignored) {
            // Not told.
        }
    }

    private void activated(Window window) {
        if (window == front) {
            return;
        }
        front = window;
        swing.tell(Ask.WINDOW_ACTIVATED, new Wire.Out().object(swing.nodes.of(window).ref));
    }

    /** The window in front, when one of the program's is. */
    Window front() {
        return manager == null ? null : manager.getActiveWindow();
    }

    /** The keyboard is on `owner`: Auri is told the object the user is on by it. */
    private void focus(Component owner, boolean again) {
        // While a menu is open the keyboard is the menus': Swing parks it on the root pane.
        if (menuOpen && !again) {
            return;
        }
        // The root pane the keyboard was parked on is no place the user is: the place it goes back to is told.
        if (owner instanceof JRootPane && (again || menus.getSelectedPath().length > 0)) {
            return;
        }
        // A cell that is a check box takes the keyboard for the moment it is toggled: the user stays on the cell.
        if (owner.getParent() instanceof JTable && ((JTable) owner.getParent()).getEditorComponent() == owner
                && !(owner instanceof JTextComponent) && !(owner instanceof JComboBox)) {
            return;
        }
        // A list of completions that takes the keyboard beside the text: the user stays in the text.
        if (!again && told != null && focused != null && swing.popups.beside(owner, focused.node.component())) {
            return;
        }
        Node node = swing.nodes.of(owner);
        Ref target = swing.focusTarget(node);
        if (target == null) {
            return;
        }
        follow(node);
        if (!again && target.equals(told)) {
            return;
        }
        told = target;
        swing.tell(Ask.FOCUSED, new Wire.Out().object(target));
    }

    /** Listen to `node` in place of what the keyboard was on. */
    private void follow(Node node) {
        if (focused != null) {
            if (node != null && focused.node.ref.equals(node.ref)) {
                return;
            }
            Node left = focused.node;
            focused.detach();
            focused = null;
            // What Auri asked to follow is followed on, though the keyboard left it.
            for (int i = 0; i < wanted.length; i++) {
                if (wanted[i] != null && wanted[i].ref.equals(left.ref) && asked[i] == null && !listened(left)) {
                    asked[i] = new Tracked(swing, left);
                    asked[i].attach();
                }
            }
        }
        if (node != null) {
            // One listener to an object: the one for the keyboard takes the place of one Auri asked for.
            for (int i = 0; i < asked.length; i++) {
                if (asked[i] != null && asked[i].node.ref.equals(node.ref)) {
                    asked[i].detach();
                    asked[i] = null;
                }
            }
            focused = new Tracked(swing, node);
            focused.attach();
        }
    }

    private boolean listened(Node node) {
        for (Tracked other : asked) {
            if (other != null && other.node.ref.equals(node.ref)) {
                return true;
            }
        }
        return false;
    }

    /**
     * Auri asked for what happens to `node` (null: to nothing more than what the keyboard is on), for one of
     * the things it follows an object for: each has a place of its own here.
     */
    void ask(int purpose, Node node) {
        if (purpose < 0 || purpose >= asked.length) {
            return;
        }
        // A part of a component (an item of a list, a cell) is followed with what holds it.
        if (node != null && !node.whole()) {
            node = swing.nodes.of(node.owner);
        }
        wanted[purpose] = node;
        if (asked[purpose] != null) {
            if (node != null && asked[purpose].node.ref.equals(node.ref)) {
                return;
            }
            asked[purpose].detach();
            asked[purpose] = null;
        }
        if (node == null || (focused != null && focused.node.ref.equals(node.ref))) {
            return;
        }
        for (Tracked other : asked) {
            if (other != null && other.node.ref.equals(node.ref)) {
                return;
            }
        }
        asked[purpose] = new Tracked(swing, node);
        asked[purpose].attach();
    }

    /** Another tab of the tabbed pane the keyboard is on was chosen. */
    void tabChosen(JTabbedPane pane) {
        if (focused == null || focused.node.component() != pane) {
            return;
        }
        Ref target = swing.focusTarget(focused.node);
        if (target != null && !target.equals(told)) {
            told = target;
            swing.tell(Ask.FOCUSED, new Wire.Out().object(target));
        }
    }

    /** The item chosen in the open menus changed. */
    @Override
    public void stateChanged(ChangeEvent e) {
        try {
            MenuElement[] path = menus.getSelectedPath();
            if (path == null || path.length == 0) {
                if (menuOpen) {
                    menuOpen = false;
                    told = null;
                    Component owner = manager.getFocusOwner();
                    if (owner != null) {
                        focus(owner, true);
                    }
                }
                return;
            }
            Component chosen = path[path.length - 1].getComponent();
            // The list of a combo box is shown as a menu, and is none: the keyboard stays on the box.
            if (path.length == 1 && (chosen instanceof ComboPopup || (chosen instanceof JPopupMenu && ((JPopupMenu) chosen).getInvoker() instanceof JComboBox))) {
                return;
            }
            menuOpen = true;
            // A menu that has just opened with nothing chosen in it: the item that opened it.
            if (chosen instanceof JPopupMenu && path.length >= 2) {
                chosen = path[path.length - 2].getComponent();
            }
            if (chosen == null) {
                return;
            }
            Ref target = swing.nodes.of(chosen).ref;
            if (target.equals(told)) {
                return;
            }
            told = target;
            swing.tell(Ask.FOCUSED, new Wire.Out().object(target));
        } catch (RuntimeException | LinkageError | AssertionError ignored) {
            // Not told.
        }
    }

    /** What Auri was last told the keyboard is on; null when it is not in the program. */
    Ref focus() {
        return told;
    }
}
