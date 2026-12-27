// What Auri asks (crates/auri/src/java_access.rs keeps the same numbers),
// and what it is told happened.
package auri.java;

public final class Ask {
    private Ask() {
    }

    public static final int SNAPSHOT = 1;
    public static final int ANCESTORS = 2;
    public static final int CHILDREN = 3;
    public static final int OUTLINE = 4;
    public static final int FOCUS = 5;
    public static final int FOCUSED_WITHIN = 6;
    public static final int FIND_ROLE = 7;
    public static final int CONTENT_TEXT = 8;
    public static final int DIALOG_TEXT = 9;
    public static final int TEXT_STATE = 10;
    public static final int TEXT_UNIT = 11;
    public static final int TEXT_RANGE = 12;
    public static final int SET_CARET = 13;
    public static final int INSERT_TEXT = 14;
    public static final int CHARACTER_EXTENTS = 15;
    public static final int RANGE_EXTENTS = 16;
    public static final int OFFSET_AT_POINT = 17;
    public static final int TEXT_FORMAT = 18;
    public static final int ACTIVATE = 19;
    public static final int GRAB_FOCUS = 20;
    public static final int CONTEXT_MENU = 21;
    public static final int SCROLL_INTO_VIEW = 22;
    public static final int SELECTED_CHILD = 23;
    public static final int SELECTION_COUNT = 24;
    public static final int CELL_OF = 25;
    public static final int CELL_AT = 26;
    public static final int TABLE_SIZE = 27;
    public static final int LOCATION = 28;
    public static final int OBJECT_AT = 29;
    public static final int SCREEN_OFFSET = 30;
    public static final int WINDOWS = 31;
    public static final int WATCH = 32;
    public static final int ACTIVE_WINDOW = 33;
    public static final int INDEX_IN_PARENT = 34;
    public static final int PARENT = 35;
    public static final int SELECTED_ROW = 36;

    /** What {@link #WATCH} is for. */
    public static final int WATCH_TEXT = 0;
    public static final int WATCH_CHANGES = 1;
    public static final int WATCH_WINDOW = 2;

    /** What happened. */
    public static final int FOCUSED = 1;
    public static final int WINDOW_ACTIVATED = 2;
    public static final int WINDOW_DEACTIVATED = 3;
    public static final int CARET_MOVED = 4;
    public static final int TEXT_INSERTED = 5;
    public static final int TEXT_DELETED = 6;
    public static final int SELECTION_CHANGED = 7;
    public static final int CHANGED = 8;
    public static final int ACTIVE_DESCENDANT = 9;
    public static final int SELECTED_CHILDREN = 10;
    public static final int ANNOUNCEMENT = 11;
    public static final int APPEARED = 12;
    public static final int PROGRESS = 13;
    public static final int TOOLKITS = 14;
    public static final int FOCUS_LOST = 15;
}
