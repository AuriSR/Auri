// Where the objects of a JavaFX program are. JavaFX counts in units of its
// own that a screen of high density shows with several pixels each; Auri is
// told pixels, of the window the object is in.
package auri.java.fx;

import java.awt.Rectangle;

import javafx.geometry.Bounds;
import javafx.scene.Node;
import javafx.stage.Window;

final class Geo {
    private Geo() {
    }

    /** How many pixels a unit of the window is, across and down. */
    static double[] scale(Window window) {
        Object across = Attr.call(window, "getOutputScaleX");
        Object down = Attr.call(window, "getOutputScaleY");
        double x = across instanceof Number ? ((Number) across).doubleValue() : 1;
        double y = down instanceof Number ? ((Number) down).doubleValue() : 1;
        return new double[] {x > 0 && !Double.isNaN(x) ? x : 1, y > 0 && !Double.isNaN(y) ? y : 1};
    }

    private static boolean real(double... numbers) {
        for (double number : numbers) {
            if (Double.isNaN(number) || Double.isInfinite(number)) {
                return false;
            }
        }
        return true;
    }

    /** The window on the screen, in pixels; null while it has no place. */
    static Rectangle onScreen(Window window) {
        double[] scale = scale(window);
        if (!real(window.getX(), window.getY(), window.getWidth(), window.getHeight())) {
            return null;
        }
        return new Rectangle((int) Math.round(window.getX() * scale[0]), (int) Math.round(window.getY() * scale[1]),
                (int) Math.round(window.getWidth() * scale[0]), (int) Math.round(window.getHeight() * scale[1]));
    }

    /** A node on the screen in JavaFX's own units; null when it is in no window. */
    static Bounds bounds(Node node) {
        try {
            Bounds area = node.localToScreen(node.getBoundsInLocal());
            return area != null && real(area.getMinX(), area.getMinY(), area.getWidth(), area.getHeight()) ? area : null;
        } catch (RuntimeException unplaced) {
            return null;
        }
    }

    /** An area of the screen, in JavaFX's units, as pixels of `window`. */
    static Rectangle inWindow(Window window, double minX, double minY, double width, double height) {
        if (window == null || !real(window.getX(), window.getY(), minX, minY, width, height)) {
            return null;
        }
        double[] scale = scale(window);
        return new Rectangle((int) Math.round((minX - window.getX()) * scale[0]), (int) Math.round((minY - window.getY()) * scale[1]),
                (int) Math.round(width * scale[0]), (int) Math.round(height * scale[1]));
    }

    /** Where an object is in its window, in pixels; null for one that has no place. */
    static Rectangle inWindow(Item item) {
        if (item.isWindow()) {
            Rectangle area = onScreen(item.window);
            return area == null ? null : new Rectangle(0, 0, area.width, area.height);
        }
        if (item.node == null) {
            return null;
        }
        Bounds area = bounds(item.node);
        return area == null ? null : inWindow(Tree.windowOf(item.node), area.getMinX(), area.getMinY(), area.getWidth(), area.getHeight());
    }

    /** A point of a window, in pixels, as a place on the screen in JavaFX's units. */
    static double[] toScreen(Window window, int x, int y) {
        double[] scale = scale(window);
        return new double[] {window.getX() + x / scale[0], window.getY() + y / scale[1]};
    }
}
