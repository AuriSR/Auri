// The numbers Auri knows the program's components by. A component keeps its
// number while the program keeps the component; nothing here keeps one alive.
package auri.java;

import java.lang.ref.ReferenceQueue;
import java.lang.ref.WeakReference;
import java.util.HashMap;
import java.util.Map;

public final class Ids {
    private static final class Kept extends WeakReference<Object> {
        final int hash;
        final int id;

        Kept(Object object, int id, ReferenceQueue<Object> queue) {
            super(object, queue);
            this.hash = System.identityHashCode(object);
            this.id = id;
        }

        @Override
        public int hashCode() {
            return hash;
        }

        @Override
        public boolean equals(Object other) {
            if (this == other) {
                return true;
            }
            if (!(other instanceof Kept)) {
                return false;
            }
            Object mine = get();
            return mine != null && mine == ((Kept) other).get();
        }
    }

    /** For looking an object up without keeping it. */
    private static final class Probe {
        final Object object;
        final int hash;

        Probe(Object object) {
            this.object = object;
            this.hash = System.identityHashCode(object);
        }

        @Override
        public int hashCode() {
            return hash;
        }

        @Override
        public boolean equals(Object other) {
            return other instanceof Kept && ((Kept) other).get() == object;
        }
    }

    private final ReferenceQueue<Object> gone = new ReferenceQueue<Object>();
    private final Map<Object, Kept> byObject = new HashMap<Object, Kept>();
    private final Map<Integer, Kept> byId = new HashMap<Integer, Kept>();
    private int next = 1;

    /** The number of `object`, given now when it has none. Never 0. */
    public synchronized int of(Object object) {
        forget();
        Kept kept = byObject.get(new Probe(object));
        if (kept != null) {
            return kept.id;
        }
        int id = next++;
        if (next <= 0) {
            next = 1;
        }
        kept = new Kept(object, id, gone);
        byObject.put(kept, kept);
        byId.put(id, kept);
        return id;
    }

    /** The object of a number; null when the program no longer keeps it. */
    public synchronized Object get(int id) {
        forget();
        Kept kept = byId.get(id);
        return kept == null ? null : kept.get();
    }

    private void forget() {
        for (Object dead = gone.poll(); dead != null; dead = gone.poll()) {
            Kept kept = (Kept) dead;
            byObject.remove(kept);
            byId.remove(kept.id);
        }
    }

    public synchronized void clear() {
        byObject.clear();
        byId.clear();
    }
}
