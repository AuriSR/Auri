// How Auri names an object of the program: a component that is kept by
// number while the program keeps it, and for what a component makes anew
// each time it is asked (the items of a list, the nodes of a tree, the cells
// of a table), the place of the object below that component: the index of
// each object in the one above it. Number 0 is the program itself.
package auri.java;

import java.util.Arrays;

public final class Ref {
    /** Deeper below a component than this, nothing is named. */
    public static final int MOST_DEPTH = 48;
    public static final Ref APPLICATION = new Ref(0, new int[0]);

    public final int id;
    public final int[] path;

    public Ref(int id, int[] path) {
        this.id = id;
        this.path = path;
    }

    public Ref(int id) {
        this(id, new int[0]);
    }

    /** The object at `index` in this one. */
    public Ref child(int index) {
        int[] deeper = Arrays.copyOf(path, path.length + 1);
        deeper[path.length] = index;
        return new Ref(id, deeper);
    }

    /** The object this one is in, when that is below the same component. */
    public Ref above() {
        return path.length == 0 ? null : new Ref(id, Arrays.copyOf(path, path.length - 1));
    }

    public boolean isApplication() {
        return id == 0;
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof Ref && ((Ref) other).id == id && Arrays.equals(((Ref) other).path, path);
    }

    @Override
    public int hashCode() {
        return 31 * id + Arrays.hashCode(path);
    }

    @Override
    public String toString() {
        StringBuilder s = new StringBuilder().append(id);
        for (int index : path) {
            s.append('/').append(index);
        }
        return s.toString();
    }
}
