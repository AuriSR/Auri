// What an object is and the states it is in, as Auri is told
// (crates/auri/src/java_wire.rs keeps the same numbers).
package auri.java;

public final class Kind {
    private Kind() {
    }

    public static final int UNKNOWN = 0;
    public static final int APPLICATION = 1;
    public static final int WINDOW = 2;
    public static final int DIALOG = 3;
    public static final int ALERT = 4;
    public static final int BUTTON = 5;
    public static final int TOGGLE_BUTTON = 6;
    public static final int CHECK_BOX = 7;
    public static final int RADIO_BUTTON = 8;
    public static final int SWITCH = 9;
    public static final int SLIDER = 10;
    public static final int SPIN_BUTTON = 11;
    public static final int COMBO_BOX = 12;
    public static final int ENTRY = 13;
    public static final int PASSWORD_ENTRY = 14;
    public static final int TEXT = 15;
    public static final int LABEL = 16;
    public static final int LINK = 17;
    public static final int HEADING = 18;
    public static final int LIST = 19;
    public static final int LIST_ITEM = 20;
    public static final int MENU = 21;
    public static final int MENU_BAR = 22;
    public static final int MENU_ITEM = 23;
    public static final int CHECK_MENU_ITEM = 24;
    public static final int RADIO_MENU_ITEM = 25;
    public static final int TAB = 26;
    public static final int TAB_LIST = 27;
    public static final int TREE = 28;
    public static final int TREE_ITEM = 29;
    public static final int TABLE = 30;
    public static final int CELL = 31;
    public static final int COLUMN_HEADER = 32;
    public static final int ROW_HEADER = 33;
    public static final int TOOL_BAR = 34;
    public static final int STATUS_BAR = 35;
    public static final int PROGRESS_BAR = 36;
    public static final int SCROLL_BAR = 37;
    public static final int SEPARATOR = 38;
    public static final int IMAGE = 39;
    public static final int DOCUMENT = 40;
    public static final int PARAGRAPH = 41;
    public static final int GROUPING = 42;
    public static final int PANEL = 43;
    public static final int FILLER = 44;
    public static final int TOOLTIP = 45;
    public static final int NOTIFICATION = 46;
    public static final int TERMINAL = 47;
    public static final int LEVEL_BAR = 48;

    // States: the bits Auri keeps them at (crates/auri-ax/src/state.rs).
    public static final long ACTIVE = 1L << 1;
    public static final long BUSY = 1L << 3;
    public static final long CHECKED = 1L << 4;
    public static final long COLLAPSED = 1L << 5;
    public static final long EDITABLE = 1L << 7;
    public static final long ENABLED = 1L << 8;
    public static final long EXPANDABLE = 1L << 9;
    public static final long EXPANDED = 1L << 10;
    public static final long FOCUSABLE = 1L << 11;
    public static final long FOCUSED = 1L << 12;
    public static final long MODAL = 1L << 16;
    public static final long MULTI_LINE = 1L << 17;
    public static final long PRESSED = 1L << 20;
    public static final long SELECTABLE = 1L << 22;
    public static final long SELECTED = 1L << 23;
    public static final long SENSITIVE = 1L << 24;
    public static final long SHOWING = 1L << 25;
    public static final long VISIBLE = 1L << 30;
    public static final long MANAGES_DESCENDANTS = 1L << 31;
    public static final long INDETERMINATE = 1L << 32;
    public static final long REQUIRED = 1L << 33;
    public static final long INVALID_ENTRY = 1L << 36;
    public static final long SUPPORTS_AUTOCOMPLETION = 1L << 37;
    public static final long VISITED = 1L << 40;
    public static final long CHECKABLE = 1L << 41;
    public static final long HAS_POPUP = 1L << 42;
    public static final long READ_ONLY = 1L << 43;

    /**
     * Words without the characters that are pictures of a font of the program's own: a button drawn with such a
     * picture has it as its text, and no one can say it. What is left names the object, or its tool tip does.
     */
    public static String spoken(String words) {
        int length = words.length();
        int at = 0;
        while (at < length) {
            int point = words.codePointAt(at);
            if (isPicture(point)) {
                break;
            }
            at += Character.charCount(point);
        }
        if (at == length) {
            return words;
        }
        StringBuilder kept = new StringBuilder(length).append(words, 0, at);
        while (at < length) {
            int point = words.codePointAt(at);
            if (!isPicture(point)) {
                kept.appendCodePoint(point);
            }
            at += Character.charCount(point);
        }
        return kept.toString();
    }

    /** The parts of Unicode kept for private use: fonts of icons put their pictures there. */
    private static boolean isPicture(int point) {
        return (point >= 0xE000 && point <= 0xF8FF) || (point >= 0xF0000 && point <= 0xFFFFD) || (point >= 0x100000 && point <= 0x10FFFD);
    }

    /** True for what holds text the user reads or writes by its characters. */
    public static boolean isText(int role) {
        return role == ENTRY || role == PASSWORD_ENTRY || role == TEXT || role == DOCUMENT || role == PARAGRAPH || role == TERMINAL;
    }
}
