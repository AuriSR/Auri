// What the objects of a JavaFX program are called. A control with words of
// its own is called by them; one that is written into or chosen from is
// called by the label the program gave it, and where the program gave none,
// by the label that stands before it, as a sighted user reads it.
package auri.java.fx;

import auri.java.Kind;

import java.util.List;

import javafx.geometry.Bounds;
import javafx.scene.Node;
import javafx.scene.Parent;
import javafx.stage.Stage;

final class Words {
    private Words() {
    }

    static final int NAME_OWN = 0;
    static final int NAME_LABELLED = 1;
    static final int NAME_NONE = 3;
    /** More of a name than this is not told. */
    private static final int MOST_NAMED = 4000;
    private static final int MOST_LABELS = 256;
    /** Nodes looked at, at most, and how deep, for the words a tab or a button is drawn with; no more words than this. */
    private static final int MOST_DRAWN = 64;
    private static final int MOST_DRAWN_DEPTH = 6;
    private static final int MOST_DRAWN_WORDS = 400;

    static String plain(String words) {
        if (words == null || words.isEmpty()) {
            return "";
        }
        String cut = words.length() > MOST_NAMED ? words.substring(0, MOST_NAMED) : words;
        return Kind.spoken(cut).replace('\u00a0', ' ').trim();
    }

    /** True for what is called by a label beside it: its own words are what it holds. */
    static boolean labelled(int kind) {
        return kind == Kind.ENTRY || kind == Kind.PASSWORD_ENTRY || kind == Kind.COMBO_BOX || kind == Kind.SPIN_BUTTON || kind == Kind.SLIDER
                || kind == Kind.PROGRESS_BAR || kind == Kind.LIST || kind == Kind.TREE || kind == Kind.TABLE || kind == Kind.SCROLL_BAR;
    }

    static String name(Item item, int kind, int[] source) {
        source[0] = NAME_OWN;
        if (item.isWindow()) {
            return item.window instanceof Stage ? plain(((Stage) item.window).getTitle()) : "";
        }
        Node node = item.node;
        if (node == null) {
            return "";
        }
        String given = plain(node.getAccessibleText());
        if (!labelled(kind)) {
            String own = plain(Attr.text(node, "TEXT"));
            if (!own.isEmpty()) {
                return own;
            }
            if (!given.isEmpty()) {
                return given;
            }
        } else if (!given.isEmpty()) {
            return given;
        }
        // By the label beside it only what a label is put beside: a button without words is not the heading above it.
        Node label = labelled(kind) ? label(node) : Attr.node(node, "LABELED_BY");
        if (label != null && !plain(Attr.text(label, "TEXT")).isEmpty()) {
            source[0] = NAME_LABELLED;
            return plain(Attr.text(label, "TEXT"));
        }
        if (drawn(kind) && node instanceof Parent) {
            // A tab or a button that is given something to show in place of its words: the words shown.
            StringBuilder shown = new StringBuilder();
            shown((Parent) node, shown, new int[] {0}, 0);
            return plain(shown.toString());
        }
        return "";
    }

    /** True for what is called by the words it is drawn with. */
    private static boolean drawn(int kind) {
        return kind == Kind.TAB || kind == Kind.BUTTON || kind == Kind.TOGGLE_BUTTON || kind == Kind.LINK || kind == Kind.MENU_ITEM
                || kind == Kind.CHECK_MENU_ITEM || kind == Kind.RADIO_MENU_ITEM || kind == Kind.CHECK_BOX || kind == Kind.RADIO_BUTTON;
    }

    /** The words drawn inside a node, in the order of its children: those of its texts, not of controls in it. */
    private static void shown(Parent in, StringBuilder words, int[] looked, int depth) {
        if (depth > MOST_DRAWN_DEPTH) {
            return;
        }
        java.util.List<Node> below;
        try {
            below = new java.util.ArrayList<Node>(in.getChildrenUnmodifiable());
        } catch (RuntimeException changing) {
            return;
        }
        for (Node node : below) {
            if (++looked[0] > MOST_DRAWN || words.length() > MOST_DRAWN_WORDS) {
                return;
            }
            if (node == null || !node.isVisible()) {
                continue;
            }
            String role = Attr.role(node);
            if (role.equals("TEXT")) {
                String text = plain(Attr.text(node, "TEXT"));
                if (!text.isEmpty()) {
                    words.append(words.length() == 0 ? "" : " ").append(text);
                }
            } else if (node instanceof Parent && Tree.passed(role)) {
                shown((Parent) node, words, looked, depth + 1);
            }
        }
    }

    /** The label of a control: the one the program names, else the one that stands before it. */
    static Node label(Node node) {
        Node named = Attr.node(node, "LABELED_BY");
        if (named != null && !plain(Attr.text(named, "TEXT")).isEmpty()) {
            return named;
        }
        return labelBefore(node);
    }

    private static Node labelBefore(Node field) {
        Parent holder = field.getParent();
        Bounds place = Geo.bounds(field);
        if (holder == null || place == null) {
            return null;
        }
        List<Node> beside;
        try {
            beside = holder.getChildrenUnmodifiable();
        } catch (RuntimeException changing) {
            return null;
        }
        Node best = null;
        double bestDistance = Double.MAX_VALUE;
        int looked = 0;
        for (Node node : beside) {
            if (++looked > MOST_LABELS) {
                break;
            }
            if (node == null || node == field || !node.isVisible() || !Attr.role(node).equals("TEXT")) {
                continue;
            }
            // A label the program gave to another control is that one's.
            Object target = Attr.call(node, "getLabelFor");
            if (target != null && target != field) {
                continue;
            }
            if (plain(Attr.text(node, "TEXT")).isEmpty()) {
                continue;
            }
            Bounds at = Geo.bounds(node);
            if (at == null) {
                continue;
            }
            double distance;
            boolean sameLine = at.getMinY() < place.getMaxY() && place.getMinY() < at.getMaxY();
            if (sameLine && at.getMaxX() <= place.getMinX() + 4) {
                distance = place.getMinX() - at.getMaxX();
            } else if (at.getMaxY() <= place.getMinY() + 4 && at.getMinX() < place.getMaxX() && place.getMinX() < at.getMinX() + Math.max(at.getWidth(), 1)) {
                // Above it: further than any label on its own line.
                distance = 10_000 + (place.getMinY() - at.getMaxY());
            } else {
                continue;
            }
            if (distance < bestDistance) {
                bestDistance = distance;
                best = node;
            }
        }
        // A label far above a control is the heading of something else.
        return bestDistance > 10_000 + 3 * Math.max(place.getHeight(), 16) ? null : best;
    }

    static String description(Item item) {
        if (item.node == null) {
            return "";
        }
        return plain(Attr.text(item.node, "HELP"));
    }

    static String placeholder(Item item) {
        return item.node == null ? "" : plain(Attr.string(item.node, "getPromptText"));
    }

    /** The key that reaches an object, as Auri writes keys. */
    static String shortcut(Item item, int kind) {
        Node node = item.node;
        if (node == null) {
            return "";
        }
        Object accelerator = Attr.get(node, "ACCELERATOR");
        if (accelerator != null) {
            String combination = combination(Attr.string(accelerator, "getName"));
            if (!combination.isEmpty()) {
                return combination;
            }
        }
        String mnemonic = Attr.text(node, "MNEMONIC");
        if (mnemonic.isEmpty() && labelled(kind)) {
            Node label = Attr.node(node, "LABELED_BY");
            mnemonic = label == null ? "" : Attr.text(label, "MNEMONIC");
        }
        if (mnemonic.isEmpty()) {
            return "";
        }
        String key = keyName(mnemonic);
        // In a menu that is open the letter alone chooses; a menu of the menu bar is reached with Alt.
        boolean inMenu = kind == Kind.MENU_ITEM || kind == Kind.CHECK_MENU_ITEM || kind == Kind.RADIO_MENU_ITEM
                || (kind == Kind.MENU && Tree.windowOf(node) instanceof javafx.stage.PopupWindow);
        return inMenu ? key : "alt+" + key;
    }

    /** A key as it is written on the keyboard: a letter in capitals, a name with its first letter so. */
    private static String keyName(String key) {
        if (key.isEmpty()) {
            return key;
        }
        return key.substring(0, 1).toUpperCase(java.util.Locale.ROOT) + (key.length() > 1 ? key.substring(1).toLowerCase(java.util.Locale.ROOT) : "");
    }

    /** "Shortcut+Shift+N" as "control+shift+N". */
    private static String combination(String name) {
        if (name == null || name.isEmpty() || name.length() > 64) {
            return "";
        }
        StringBuilder keys = new StringBuilder();
        String[] parts = name.split("\\+");
        for (int i = 0; i < parts.length; i++) {
            String part = parts[i].trim();
            if (part.isEmpty()) {
                // The key "+" itself.
                part = "plus";
            }
            String lower = part.toLowerCase(java.util.Locale.ROOT);
            if (i < parts.length - 1) {
                if (lower.equals("shortcut") || lower.equals("ctrl")) {
                    lower = "control";
                } else if (lower.equals("meta")) {
                    lower = "super";
                }
            } else if (lower.length() > 1 && lower.charAt(0) == '\'' && lower.charAt(lower.length() - 1) == '\'') {
                lower = lower.substring(1, lower.length() - 1);
            }
            if (keys.length() > 0) {
                keys.append('+');
            }
            keys.append(i < parts.length - 1 ? lower : keyName(lower.replace(' ', '_')));
        }
        return keys.toString();
    }
}
