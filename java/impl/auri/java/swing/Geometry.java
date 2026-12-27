// Where Swing objects are, in the coordinates of their window as the screen
// counts them: Java counts in its own units when the screen is scaled.
package auri.java.swing;

import java.awt.Component;
import java.awt.GraphicsConfiguration;
import java.awt.Point;
import java.awt.Rectangle;
import java.awt.Window;

import javax.accessibility.AccessibleComponent;
import javax.swing.SwingUtilities;

final class Geometry {
    private Geometry() {
    }

    static Window windowOf(Component component) {
        return component instanceof Window ? (Window) component : SwingUtilities.getWindowAncestor(component);
    }

    /** How many of the screen's points one of Java's units is, where `component` is shown. */
    static double scale(Component component) {
        try {
            GraphicsConfiguration configuration = component.getGraphicsConfiguration();
            if (configuration != null) {
                double scale = configuration.getDefaultTransform().getScaleX();
                if (scale > 0) {
                    return scale;
                }
            }
        } catch (RuntimeException ignored) {
            // Unscaled.
        }
        return 1.0;
    }

    /** Where the object is in its window; null when it is not on the screen, or has no size. */
    static Rectangle inWindow(Node node) {
        try {
            Window window = windowOf(node.owner);
            if (window == null || !window.isShowing()) {
                return null;
            }
            Point origin = window.getLocationOnScreen();
            Point at;
            int width;
            int height;
            if (node.whole()) {
                if (!node.owner.isShowing()) {
                    return null;
                }
                at = node.owner.getLocationOnScreen();
                width = node.owner.getWidth();
                height = node.owner.getHeight();
            } else {
                AccessibleComponent part = node.context == null ? null : node.context.getAccessibleComponent();
                if (part == null || !part.isShowing()) {
                    return null;
                }
                at = part.getLocationOnScreen();
                Rectangle bounds = part.getBounds();
                if (at == null || bounds == null) {
                    return null;
                }
                width = bounds.width;
                height = bounds.height;
            }
            if (width <= 0 || height <= 0) {
                return null;
            }
            return scaled(node.owner, new Rectangle(at.x - origin.x, at.y - origin.y, width, height));
        } catch (RuntimeException e) {
            return null;
        }
    }

    /** A rectangle of `component`'s own coordinates, in its window's. */
    static Rectangle inWindow(Component component, Rectangle local) {
        try {
            Window window = windowOf(component);
            if (window == null || local == null || !component.isShowing()) {
                return null;
            }
            Point at = SwingUtilities.convertPoint(component, local.x, local.y, window);
            return scaled(component, new Rectangle(at.x, at.y, local.width, local.height));
        } catch (RuntimeException e) {
            return null;
        }
    }

    /** A point of the window (as the screen counts) in `component`'s own coordinates. */
    static Point fromWindow(Component component, int x, int y) {
        Window window = windowOf(component);
        if (window == null) {
            return null;
        }
        double scale = scale(component);
        return SwingUtilities.convertPoint(window, (int) Math.round(x / scale), (int) Math.round(y / scale), component);
    }

    private static Rectangle scaled(Component component, Rectangle r) {
        double scale = scale(component);
        if (scale == 1.0) {
            return r;
        }
        return new Rectangle((int) Math.round(r.x * scale), (int) Math.round(r.y * scale), (int) Math.round(r.width * scale), (int) Math.round(r.height * scale));
    }

    /** Where the window of `component` is on the screen, as the screen counts; null when it is not shown. */
    static Point windowOnScreen(Component component) {
        try {
            Window window = windowOf(component);
            if (window == null || !window.isShowing()) {
                return null;
            }
            Point at = window.getLocationOnScreen();
            double scale = scale(window);
            return new Point((int) Math.round(at.x * scale), (int) Math.round(at.y * scale));
        } catch (RuntimeException e) {
            return null;
        }
    }
}
