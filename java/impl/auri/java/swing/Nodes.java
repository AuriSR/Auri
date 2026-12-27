// Finding the objects of a Swing or AWT program, and what is above and inside
// each. The tree is the Java Accessibility API's, mended where Swing leaves
// it broken: a component that offers nothing of itself hides everything
// inside it there, and has no place in what is above its own content; here
// what is inside it is found all the same, and what is above an object is
// the nearest component that offers something.
package auri.java.swing;

import auri.java.Ids;
import auri.java.Link;
import auri.java.Ref;

import java.awt.Component;
import java.awt.Container;
import java.awt.Window;
import java.util.ArrayList;
import java.util.List;

import javax.accessibility.Accessible;
import javax.accessibility.AccessibleContext;
import javax.swing.JMenu;
import javax.swing.JPopupMenu;

final class Nodes {
    /** Components that offer nothing, looked into for the ones inside them that do: so many at most. */
    private static final int MOST_HIDDEN = 256;

    final Ids ids;

    Nodes(Ids ids) {
        this.ids = ids;
    }

    Node resolve(Ref ref) throws Link.Gone {
        Object kept = ref == null ? null : ids.get(ref.id);
        if (!(kept instanceof Component)) {
            throw new Link.Gone();
        }
        Component owner = (Component) kept;
        Accessible accessible = owner instanceof Accessible ? (Accessible) owner : null;
        AccessibleContext context = owner.getAccessibleContext();
        AccessibleContext above = null;
        for (int index : ref.path) {
            if (context == null || index < 0 || index >= context.getAccessibleChildrenCount()) {
                throw new Link.Gone();
            }
            Accessible child = context.getAccessibleChild(index);
            AccessibleContext inner = child == null ? null : child.getAccessibleContext();
            if (inner == null) {
                throw new Link.Gone();
            }
            accessible = child;
            above = context;
            context = inner;
        }
        return new Node(ref, owner, accessible, context, above);
    }

    Node of(Component component) {
        Accessible accessible = component instanceof Accessible ? (Accessible) component : null;
        return new Node(new Ref(ids.of(component)), component, accessible, component.getAccessibleContext(), null);
    }

    /** The name of an object the API hands out: a component by its number, anything else by its place below one. */
    Ref refOf(Accessible accessible) {
        if (accessible == null) {
            return null;
        }
        if (accessible instanceof Component) {
            return new Ref(ids.of(accessible));
        }
        int[] reversed = new int[Ref.MOST_DEPTH];
        int depth = 0;
        Accessible current = accessible;
        while (!(current instanceof Component)) {
            AccessibleContext context = current.getAccessibleContext();
            if (context == null || depth == Ref.MOST_DEPTH) {
                return null;
            }
            int index = context.getAccessibleIndexInParent();
            Accessible parent = context.getAccessibleParent();
            if (index < 0 || parent == null || parent == current) {
                return null;
            }
            reversed[depth++] = index;
            current = parent;
        }
        int[] path = new int[depth];
        for (int i = 0; i < depth; i++) {
            path[i] = reversed[depth - 1 - i];
        }
        return new Ref(ids.of(current), path);
    }

    Node offered(Accessible accessible) {
        Ref ref = refOf(accessible);
        if (ref == null) {
            return null;
        }
        try {
            return resolve(ref);
        } catch (Link.Gone e) {
            return null;
        }
    }

    /** What the object is in; null for a window, which is in the program itself. */
    Node parent(Node node) {
        if (!node.whole()) {
            try {
                return resolve(node.ref.above());
            } catch (Link.Gone e) {
                return null;
            }
        }
        Component component = node.owner;
        if (component instanceof Window) {
            return null;
        }
        // A menu is opened by the item that names it, wherever Swing shows it.
        if (component instanceof JPopupMenu) {
            Component invoker = ((JPopupMenu) component).getInvoker();
            if (invoker instanceof JMenu) {
                return of(invoker);
            }
        }
        Accessible said = null;
        if (node.context != null) {
            try {
                said = node.context.getAccessibleParent();
            } catch (RuntimeException ignored) {
                // Looked for among the components below.
            }
        }
        if (said != null && said != component) {
            Node found = offered(said);
            if (found != null) {
                return found;
            }
        }
        for (Container up = component.getParent(); up != null; up = up.getParent()) {
            if (up instanceof Accessible || up instanceof Window) {
                return of((Component) up);
            }
        }
        return null;
    }

    /** How many objects are inside `node`. */
    int childCount(Node node) {
        int count = node.context == null ? 0 : Math.max(0, node.context.getAccessibleChildrenCount());
        return count + hidden(node).size();
    }

    /** The object inside `node` at `index`; null when there is none. */
    Ref child(Node node, int index) {
        if (index < 0) {
            return null;
        }
        int offered = node.context == null ? 0 : Math.max(0, node.context.getAccessibleChildrenCount());
        if (index < offered) {
            Accessible child = node.context.getAccessibleChild(index);
            if (child == null) {
                return null;
            }
            return child instanceof Component ? new Ref(ids.of(child)) : node.ref.child(index);
        }
        List<Component> hidden = hidden(node);
        int at = index - offered;
        return at < hidden.size() ? new Ref(ids.of(hidden.get(at))) : null;
    }

    /** The objects inside `node` from `start`, `most` at most. */
    List<Ref> children(Node node, int start, int most) {
        List<Ref> children = new ArrayList<Ref>();
        int offered = node.context == null ? 0 : Math.max(0, node.context.getAccessibleChildrenCount());
        for (int i = Math.max(0, start); i < offered && children.size() < most; i++) {
            Accessible child = node.context.getAccessibleChild(i);
            if (child != null) {
                children.add(child instanceof Component ? new Ref(ids.of(child)) : node.ref.child(i));
            }
        }
        if (children.size() < most) {
            List<Component> hidden = hidden(node);
            for (int i = Math.max(0, start - offered); i < hidden.size() && children.size() < most; i++) {
                children.add(new Ref(ids.of(hidden.get(i))));
            }
        }
        return children;
    }

    /**
     * The components that offer something, inside the components of `node` that offer nothing: Swing leaves
     * them out of what `node` says is inside it. None for an object that says itself what is inside it.
     */
    private List<Component> hidden(Node node) {
        List<Component> found = new ArrayList<Component>();
        if (!node.whole() || !(node.owner instanceof Container)) {
            return found;
        }
        Container container = (Container) node.owner;
        // A component that offers nothing itself has everything inside it "hidden".
        boolean offers = node.context != null;
        List<Container> open = new ArrayList<Container>();
        addHidden(container, offers, found, open);
        for (int i = 0; i < open.size() && i < MOST_HIDDEN; i++) {
            addHidden(open.get(i), false, found, open);
        }
        return found;
    }

    private static void addHidden(Container container, boolean offers, List<Component> found, List<Container> open) {
        int n = container.getComponentCount();
        for (int i = 0; i < n; i++) {
            Component child = container.getComponent(i);
            if (child instanceof Accessible) {
                // Told by the container itself when it offers its content.
                if (!offers) {
                    found.add(child);
                }
            } else if (child instanceof Container && open.size() < MOST_HIDDEN) {
                open.add((Container) child);
            }
        }
    }

    /** The place of a whole component among the objects inside what holds it; -1 when it cannot be told. */
    int indexInParent(Node node) {
        if (!node.whole()) {
            return node.ref.path[node.ref.path.length - 1];
        }
        Node parent = parent(node);
        if (parent == null) {
            return -1;
        }
        int count = childCount(parent);
        Ref wanted = node.ref;
        for (int i = 0; i < count && i < 4096; i++) {
            if (wanted.equals(child(parent, i))) {
                return i;
            }
        }
        return -1;
    }
}
