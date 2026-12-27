// One object of a JavaFX program that Auri is told the changes of. JavaFX
// tells nobody on Linux what changes: what the object is like is kept, looked
// at again whenever its window was drawn anew, and what differs is told.
package auri.java.fx;

import auri.java.Ask;
import auri.java.Kind;
import auri.java.Ref;
import auri.java.Wire;

import javafx.scene.Node;

final class Watched {
    /** A text longer than this is not compared: its caret is still followed. */
    private static final int MOST_COMPARED = 2_000_000;
    /** More of a change than this is told without its words. */
    private static final int MOST_TOLD = 8192;

    private final Fx fx;
    final Item item;
    /** The control that holds the text, when the object has one. */
    private final Node field;
    private final boolean secret;
    private String text;
    private int length;
    private int caret;
    private int[] selection = {0, 0};
    private Ref active;
    private long activeLook;
    private long look;
    private Ref suggested;

    /** `item`: the object itself; a row is followed with the list, tree or table that holds it. */
    Watched(Fx fx, Item item) {
        this.fx = fx;
        this.item = item;
        this.field = Texts.field(item);
        this.secret = field != null && Texts.secret(field);
        if (field != null) {
            text = Texts.all(field);
            length = text.length();
            if (length > MOST_COMPARED) {
                text = null;
            }
            caret = Texts.caret(field);
            selection = Texts.selection(field);
        }
        active = fx.active(item);
        activeLook = lookOf(active);
        look = lookOf(item);
        suggested = field == null ? null : fx.reads.suggested(item);
    }

    private Wire.Out about() {
        return new Wire.Out().object(item.ref);
    }

    /** What is said of an object, as one number: when it differs, the object changed. */
    private long lookOf(Item of) {
        if (of == null || of.node == null) {
            return 0;
        }
        int kind = fx.kind(of);
        long states = Kinds.states(fx, of, kind) & ~(Kind.FOCUSED | Kind.SHOWING | Kind.VISIBLE);
        Wire.Out value = new Wire.Out();
        Shot.value(of, kind, value);
        long hash = states * 31 + java.util.Arrays.hashCode(value.bytes());
        return hash * 31 + (Words.labelled(kind) ? 0 : Attr.text(of.node, "TEXT").hashCode());
    }

    private long lookOf(Ref ref) {
        if (ref == null) {
            return 0;
        }
        try {
            return lookOf(fx.tree.resolve(ref));
        } catch (Exception gone) {
            return 0;
        }
    }

    /** Tell what differs from when the object was last looked at. */
    void look(boolean userIsHere) {
        if (item.node == null || item.node.getScene() == null) {
            return;
        }
        if (field != null) {
            text();
        }
        Ref now = fx.active(item);
        if (now != null && !now.equals(active)) {
            active = now;
            activeLook = lookOf(now);
            fx.tell(Ask.ACTIVE_DESCENDANT, about().object(now));
        } else if (now != null) {
            long seen = lookOf(now);
            if (seen != activeLook) {
                activeLook = seen;
                fx.tell(Ask.CHANGED, new Wire.Out().object(now));
            }
        } else {
            active = null;
        }
        long seen = lookOf(item);
        if (seen != look) {
            look = seen;
            fx.tell(Ask.CHANGED, about());
        }
        if (field != null && userIsHere) {
            // A list of suggestions beside the text the user writes in: the one chosen in it.
            Ref offered = fx.reads.suggested(item);
            if (offered != null && !offered.equals(suggested)) {
                fx.tell(Ask.ACTIVE_DESCENDANT, about().object(offered));
            }
            suggested = offered;
        }
    }

    private void text() {
        int caretNow = Texts.caret(field);
        int[] selectionNow = Texts.selection(field);
        int lengthNow = Attr.whole(field, "getLength", -1);
        boolean moved = caretNow != caret || selectionNow[0] != selection[0] || selectionNow[1] != selection[1];
        // The words are fetched only when something says they may differ: a long text costs to fetch.
        if (lengthNow < 0 || lengthNow != length || moved) {
            // A text too long to compare is not fetched to learn that.
            String now = lengthNow > MOST_COMPARED ? null : Texts.all(field);
            lengthNow = now == null ? lengthNow : now.length();
            if (now == null || lengthNow > MOST_COMPARED) {
                if (text != null || lengthNow != length) {
                    fx.tell(Ask.CHANGED, about());
                }
                text = null;
            } else {
                if (text != null && !now.equals(text)) {
                    changed(text, now, caretNow);
                }
                text = now;
            }
            length = lengthNow;
        }
        if (caretNow != caret) {
            fx.tell(Ask.CARET_MOVED, about().i32(Math.min(caretNow, length)));
        }
        boolean was = selection[1] > selection[0];
        boolean is = selectionNow[1] > selectionNow[0];
        if ((was || is) && (selectionNow[0] != selection[0] || selectionNow[1] != selection[1])) {
            fx.tell(Ask.SELECTION_CHANGED, about());
        }
        caret = caretNow;
        selection = selectionNow;
    }

    /** Tell how `before` became `now`: what was taken out, then what was put in. */
    private void changed(String before, String now, int caretNow) {
        int most = Math.min(before.length(), now.length());
        int head = 0;
        while (head < most && before.charAt(head) == now.charAt(head)) {
            head++;
        }
        int tail = 0;
        while (tail < most - head && before.charAt(before.length() - 1 - tail) == now.charAt(now.length() - 1 - tail)) {
            tail++;
        }
        int removed = before.length() - head - tail;
        int put = now.length() - head - tail;
        int start = head;
        // Among equal characters (a letter typed after the same letter) the change is where the caret says.
        if (removed == 0 && put > 0 && caretNow >= put && caretNow <= now.length() && caretNow - put < start
                && before.equals(now.substring(0, caretNow - put) + now.substring(caretNow))) {
            start = caretNow - put;
        } else if (put == 0 && removed > 0 && caretNow < start && caretNow + removed <= before.length()
                && now.equals(before.substring(0, caretNow) + before.substring(caretNow + removed))) {
            start = caretNow;
        }
        if (removed > 0) {
            String words = secret || removed > MOST_TOLD ? "" : before.substring(start, start + removed);
            fx.tell(Ask.TEXT_DELETED, about().i32(start).i32(removed).text(words));
        }
        if (put > 0) {
            String words = secret || put > MOST_TOLD ? "" : now.substring(start, start + put);
            fx.tell(Ask.TEXT_INSERTED, about().i32(start).i32(put).text(words));
        }
    }

    /** The row the user is on in it, as last seen. */
    Ref active() {
        return active;
    }

    /** True for an object whose text JavaFX's own controls do not hold: nothing but looking tells its changes. */
    boolean ownText() {
        return field != null && !field.getClass().getName().startsWith("javafx.");
    }
}
