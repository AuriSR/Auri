// What a Swing or AWT object is, and the states it is in, in Auri's words.
//
// The Java Accessibility API says what draws an item, not what the item is:
// an item of a list, a node of a tree and a cell of a table are all "label"
// (what Swing draws them with). Here each is what the object it is in makes
// it. States that only say how Swing shows a thing (a menu item under the
// pointer is "selected", a check box held down is "pressed") are left out.
package auri.java.swing;

import auri.java.Kind;

import java.awt.Component;
import java.awt.Dialog;
import java.awt.Window;
import java.util.HashMap;
import java.util.Locale;
import java.util.Map;

import javax.accessibility.AccessibleContext;
import javax.accessibility.AccessibleRole;
import javax.accessibility.AccessibleState;
import javax.accessibility.AccessibleStateSet;
import javax.swing.JCheckBoxMenuItem;
import javax.swing.JComboBox;
import javax.swing.JComponent;
import javax.swing.JList;
import javax.swing.JMenu;
import javax.swing.JOptionPane;
import javax.swing.JRadioButtonMenuItem;
import javax.swing.JSpinner;
import javax.swing.JTable;
import javax.swing.JTree;
import javax.swing.SwingUtilities;
import javax.swing.border.Border;
import javax.swing.border.CompoundBorder;
import javax.swing.border.TitledBorder;
import javax.swing.table.JTableHeader;
import javax.swing.text.JTextComponent;

final class Roles {
    private Roles() {
    }

    private static final Map<AccessibleRole, Integer> KNOWN = new HashMap<AccessibleRole, Integer>();
    /** The same by the name a role has in English: for a role a program made itself. */
    private static final Map<String, Integer> NAMED = new HashMap<String, Integer>();

    private static void know(AccessibleRole role, int kind) {
        KNOWN.put(role, kind);
        try {
            NAMED.put(role.toDisplayString(Locale.US).toLowerCase(Locale.ROOT), kind);
        } catch (RuntimeException ignored) {
            // Known by the role itself only.
        }
    }

    static {
        know(AccessibleRole.ALERT, Kind.ALERT);
        know(AccessibleRole.AWT_COMPONENT, Kind.PANEL);
        know(AccessibleRole.CANVAS, Kind.PANEL);
        know(AccessibleRole.CHECK_BOX, Kind.CHECK_BOX);
        know(AccessibleRole.COLOR_CHOOSER, Kind.GROUPING);
        know(AccessibleRole.COLUMN_HEADER, Kind.COLUMN_HEADER);
        know(AccessibleRole.COMBO_BOX, Kind.COMBO_BOX);
        know(AccessibleRole.DATE_EDITOR, Kind.ENTRY);
        know(AccessibleRole.DESKTOP_ICON, Kind.BUTTON);
        know(AccessibleRole.DESKTOP_PANE, Kind.PANEL);
        know(AccessibleRole.DIALOG, Kind.DIALOG);
        know(AccessibleRole.DIRECTORY_PANE, Kind.GROUPING);
        know(AccessibleRole.EDITBAR, Kind.ENTRY);
        know(AccessibleRole.FILE_CHOOSER, Kind.GROUPING);
        know(AccessibleRole.FILLER, Kind.FILLER);
        know(AccessibleRole.FONT_CHOOSER, Kind.GROUPING);
        know(AccessibleRole.FOOTER, Kind.PANEL);
        know(AccessibleRole.FRAME, Kind.WINDOW);
        know(AccessibleRole.GLASS_PANE, Kind.FILLER);
        know(AccessibleRole.GROUP_BOX, Kind.GROUPING);
        know(AccessibleRole.HEADER, Kind.PANEL);
        know(AccessibleRole.HTML_CONTAINER, Kind.PANEL);
        know(AccessibleRole.HYPERLINK, Kind.LINK);
        know(AccessibleRole.ICON, Kind.IMAGE);
        know(AccessibleRole.INTERNAL_FRAME, Kind.GROUPING);
        know(AccessibleRole.LABEL, Kind.LABEL);
        know(AccessibleRole.LAYERED_PANE, Kind.FILLER);
        know(AccessibleRole.LIST, Kind.LIST);
        know(AccessibleRole.LIST_ITEM, Kind.LIST_ITEM);
        know(AccessibleRole.MENU, Kind.MENU);
        know(AccessibleRole.MENU_BAR, Kind.MENU_BAR);
        know(AccessibleRole.MENU_ITEM, Kind.MENU_ITEM);
        know(AccessibleRole.OPTION_PANE, Kind.PANEL);
        know(AccessibleRole.PAGE_TAB, Kind.TAB);
        know(AccessibleRole.PAGE_TAB_LIST, Kind.TAB_LIST);
        know(AccessibleRole.PANEL, Kind.PANEL);
        know(AccessibleRole.PARAGRAPH, Kind.PARAGRAPH);
        know(AccessibleRole.PASSWORD_TEXT, Kind.PASSWORD_ENTRY);
        know(AccessibleRole.POPUP_MENU, Kind.MENU);
        know(AccessibleRole.PROGRESS_BAR, Kind.PROGRESS_BAR);
        know(AccessibleRole.PROGRESS_MONITOR, Kind.PANEL);
        know(AccessibleRole.PUSH_BUTTON, Kind.BUTTON);
        know(AccessibleRole.RADIO_BUTTON, Kind.RADIO_BUTTON);
        know(AccessibleRole.ROOT_PANE, Kind.FILLER);
        know(AccessibleRole.ROW_HEADER, Kind.ROW_HEADER);
        know(AccessibleRole.RULER, Kind.PANEL);
        know(AccessibleRole.SCROLL_BAR, Kind.SCROLL_BAR);
        know(AccessibleRole.SCROLL_PANE, Kind.FILLER);
        know(AccessibleRole.SEPARATOR, Kind.SEPARATOR);
        know(AccessibleRole.SLIDER, Kind.SLIDER);
        know(AccessibleRole.SPIN_BOX, Kind.SPIN_BUTTON);
        know(AccessibleRole.SPLIT_PANE, Kind.PANEL);
        know(AccessibleRole.STATUS_BAR, Kind.STATUS_BAR);
        know(AccessibleRole.SWING_COMPONENT, Kind.PANEL);
        know(AccessibleRole.TABLE, Kind.TABLE);
        know(AccessibleRole.TEXT, Kind.TEXT);
        know(AccessibleRole.TOGGLE_BUTTON, Kind.TOGGLE_BUTTON);
        know(AccessibleRole.TOOL_BAR, Kind.TOOL_BAR);
        know(AccessibleRole.TOOL_TIP, Kind.TOOLTIP);
        know(AccessibleRole.TREE, Kind.TREE);
        know(AccessibleRole.UNKNOWN, Kind.PANEL);
        know(AccessibleRole.VIEWPORT, Kind.FILLER);
        know(AccessibleRole.WINDOW, Kind.WINDOW);
    }

    /** What the API calls the object, before what it is in is looked at. */
    private static int said(AccessibleContext context) {
        AccessibleRole role = null;
        try {
            role = context.getAccessibleRole();
        } catch (RuntimeException ignored) {
            // A panel, as anything that does not say.
        }
        if (role == null) {
            return Kind.PANEL;
        }
        Integer known = KNOWN.get(role);
        if (known == null) {
            try {
                known = NAMED.get(role.toDisplayString(Locale.US).toLowerCase(Locale.ROOT));
            } catch (RuntimeException ignored) {
                // A panel.
            }
        }
        return known == null ? Kind.PANEL : known;
    }

    static int of(Node node) {
        AccessibleContext context = node.context;
        Component component = node.component();
        if (context == null) {
            if (component instanceof Dialog) {
                return Kind.DIALOG;
            }
            return component instanceof Window ? Kind.WINDOW : Kind.PANEL;
        }
        int said = said(context);
        if (!node.whole()) {
            // A part of a component: what the component makes it.
            int holder = said(node.owner.getAccessibleContext() == null ? context : node.owner.getAccessibleContext());
            if (node.owner instanceof JTree || holder == Kind.TREE) {
                return Kind.TREE_ITEM;
            }
            if (node.owner instanceof JTableHeader) {
                return Kind.COLUMN_HEADER;
            }
            if (node.owner instanceof JTable || holder == Kind.TABLE) {
                return said == Kind.COLUMN_HEADER || said == Kind.ROW_HEADER ? said : Kind.CELL;
            }
            if (node.owner instanceof JList || holder == Kind.LIST) {
                return Kind.LIST_ITEM;
            }
            if (said == Kind.LABEL && node.above != null && said(node.above) == Kind.LIST) {
                return Kind.LIST_ITEM;
            }
        }
        // An item made from the class of a checked one that says it is a plain item is plain: an IDE makes
        // all its items from one class.
        if (component instanceof JCheckBoxMenuItem) {
            return said(context) == Kind.MENU_ITEM ? Kind.MENU_ITEM : Kind.CHECK_MENU_ITEM;
        }
        if (component instanceof JRadioButtonMenuItem) {
            return Kind.RADIO_MENU_ITEM;
        }
        // The box a message is shown in is no alert of its own: its dialog is read.
        if (component instanceof JOptionPane) {
            return Kind.PANEL;
        }
        // The field of a spinner is the spinner to the user: what is typed in it steps with the arrows.
        if (component instanceof JTextComponent && SwingUtilities.getAncestorOfClass(JSpinner.class, component) != null) {
            return Kind.SPIN_BUTTON;
        }
        if (said == Kind.TEXT) {
            return has(context, AccessibleState.EDITABLE) ? Kind.ENTRY : Kind.TEXT;
        }
        // A panel with a title drawn around it groups what is inside it.
        if (said == Kind.PANEL && component instanceof JComponent && titled(((JComponent) component).getBorder())) {
            return Kind.GROUPING;
        }
        return said;
    }

    private static boolean titled(Border border) {
        if (border instanceof TitledBorder) {
            String title = ((TitledBorder) border).getTitle();
            return title != null && !title.trim().isEmpty();
        }
        if (border instanceof CompoundBorder) {
            return titled(((CompoundBorder) border).getOutsideBorder()) || titled(((CompoundBorder) border).getInsideBorder());
        }
        return false;
    }

    static boolean has(AccessibleContext context, AccessibleState state) {
        try {
            AccessibleStateSet set = context.getAccessibleStateSet();
            return set != null && set.contains(state);
        } catch (RuntimeException e) {
            return false;
        }
    }

    /** True for an item or a cell that its list or table draws as a check box: a value that is yes or no. */
    static boolean drawnAsCheckBox(AccessibleContext context) {
        try {
            return context != null && context.getAccessibleRole() == AccessibleRole.CHECK_BOX;
        } catch (RuntimeException e) {
            return false;
        }
    }

    /** True for the window the user works in; a window with nothing behind it is that one while it holds the keyboard. */
    private static boolean active(Window window) {
        if (window.isActive()) {
            return true;
        }
        Window owner = window.getOwner();
        return window.isFocused() && (owner == null || !owner.isShowing());
    }

    static long states(Node node, int role) {
        AccessibleContext context = node.context;
        Component component = node.component();
        if (context == null) {
            long bits = 0;
            if (node.owner.isShowing()) {
                bits |= Kind.SHOWING | Kind.VISIBLE;
            }
            if (node.owner.isEnabled()) {
                bits |= Kind.ENABLED | Kind.SENSITIVE;
            }
            if (node.owner.isFocusOwner()) {
                bits |= Kind.FOCUSED | Kind.FOCUSABLE;
            }
            return bits;
        }
        AccessibleStateSet set = null;
        try {
            set = context.getAccessibleStateSet();
        } catch (RuntimeException ignored) {
            // No states.
        }
        if (set == null) {
            set = new AccessibleStateSet();
        }
        long bits = 0;
        boolean menu = role == Kind.MENU || role == Kind.MENU_ITEM || role == Kind.CHECK_MENU_ITEM || role == Kind.RADIO_MENU_ITEM;
        boolean checks = role == Kind.CHECK_BOX || role == Kind.RADIO_BUTTON || role == Kind.CHECK_MENU_ITEM || role == Kind.RADIO_MENU_ITEM;
        // Swing calls every window that holds the keyboard active; the active one is the frame or the dialog
        // the user works in, and a list it opens beside what is written is not.
        Component whole = node.whole() ? node.component() : null;
        if (whole instanceof Window ? active((Window) whole) : set.contains(AccessibleState.ACTIVE)) {
            bits |= Kind.ACTIVE;
        }
        if (set.contains(AccessibleState.BUSY)) {
            bits |= Kind.BUSY;
        }
        // A plain menu item is "checked" by nothing; a menu that is open says so in Swing.
        if (set.contains(AccessibleState.CHECKED) && role != Kind.MENU && role != Kind.MENU_ITEM) {
            bits |= Kind.CHECKED;
        }
        if (checks || role == Kind.SWITCH || (!node.whole() && drawnAsCheckBox(context))) {
            bits |= Kind.CHECKABLE;
        }
        if (set.contains(AccessibleState.EDITABLE)) {
            bits |= Kind.EDITABLE;
        }
        // An item drawn by its list is as available as the list.
        if (set.contains(AccessibleState.ENABLED) || (!node.whole() && node.owner.isEnabled())) {
            bits |= Kind.ENABLED | Kind.SENSITIVE;
        }
        if (set.contains(AccessibleState.EXPANDABLE)) {
            bits |= Kind.EXPANDABLE;
            bits |= set.contains(AccessibleState.EXPANDED) ? Kind.EXPANDED : Kind.COLLAPSED;
        } else if (set.contains(AccessibleState.EXPANDED)) {
            bits |= Kind.EXPANDABLE | Kind.EXPANDED;
        }
        if (set.contains(AccessibleState.FOCUSABLE)) {
            bits |= Kind.FOCUSABLE;
        }
        if (set.contains(AccessibleState.FOCUSED)) {
            bits |= Kind.FOCUSED | Kind.FOCUSABLE;
        }
        if (set.contains(AccessibleState.INDETERMINATE)) {
            bits |= Kind.INDETERMINATE;
        }
        if (set.contains(AccessibleState.MODAL)) {
            bits |= Kind.MODAL;
        }
        if (set.contains(AccessibleState.MULTI_LINE)) {
            bits |= Kind.MULTI_LINE;
        }
        if (set.contains(AccessibleState.PRESSED) && role == Kind.TOGGLE_BUTTON) {
            bits |= Kind.PRESSED;
        }
        if (set.contains(AccessibleState.SELECTABLE)) {
            bits |= Kind.SELECTABLE;
        }
        if (set.contains(AccessibleState.SELECTED) && !menu) {
            bits |= Kind.SELECTED;
        }
        if (set.contains(AccessibleState.SHOWING)) {
            bits |= Kind.SHOWING;
        }
        if (set.contains(AccessibleState.VISIBLE)) {
            bits |= Kind.VISIBLE;
        }
        if (set.contains(AccessibleState.MANAGES_DESCENDANTS) || component instanceof JList || component instanceof JTree || component instanceof JTable) {
            bits |= Kind.MANAGES_DESCENDANTS;
        }
        // A combo box opens its list.
        if (component instanceof JComboBox) {
            bits &= ~(Kind.EXPANDED | Kind.COLLAPSED);
            bits |= Kind.EXPANDABLE | (((JComboBox<?>) component).isPopupVisible() ? Kind.EXPANDED : Kind.COLLAPSED);
        }
        // A menu inside a menu opens another.
        if (component instanceof JMenu && !((JMenu) component).isTopLevelMenu()) {
            bits |= Kind.HAS_POPUP;
        }
        if (role == Kind.TEXT) {
            bits |= Kind.READ_ONLY;
        }
        return bits;
    }
}
