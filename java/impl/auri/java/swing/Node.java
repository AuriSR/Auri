// One object of the program, found: the component Auri knows by number, and
// what the Java Accessibility API gives for the object itself.
package auri.java.swing;

import auri.java.Ref;

import java.awt.Component;

import javax.accessibility.Accessible;
import javax.accessibility.AccessibleContext;

final class Node {
    final Ref ref;
    /** The component the number is of: the object itself, or the one it is a part of. */
    final Component owner;
    /** Null for a component that offers nothing of itself. */
    final Accessible accessible;
    final AccessibleContext context;
    /** What the object above it offers, when it is a part of a component. */
    final AccessibleContext above;

    Node(Ref ref, Component owner, Accessible accessible, AccessibleContext context, AccessibleContext above) {
        this.ref = ref;
        this.owner = owner;
        this.accessible = accessible;
        this.context = context;
        this.above = above;
    }

    /** True for the component itself, not a part of one. */
    boolean whole() {
        return ref.path.length == 0;
    }

    /** The component, when the object is one. */
    Component component() {
        return whole() ? owner : null;
    }
}
