// What Auri is told of one Swing object at once: what it is, what it is
// called, its states and value, and where it stands among its like
// (crates/auri/src/java_wire.rs reads it). Never the text of a field.
package auri.java.swing;

import auri.java.Kind;
import auri.java.Ref;
import auri.java.Wire;

import java.awt.Component;
import java.awt.Dialog;
import java.awt.Frame;
import java.awt.Window;
import java.util.Enumeration;

import javax.accessibility.Accessible;
import javax.accessibility.AccessibleContext;
import javax.accessibility.AccessibleSelection;
import javax.accessibility.AccessibleState;
import javax.accessibility.AccessibleValue;
import javax.swing.AbstractButton;
import javax.swing.ButtonGroup;
import javax.swing.ButtonModel;
import javax.swing.DefaultButtonModel;
import javax.swing.JComboBox;
import javax.swing.JComponent;
import javax.swing.JPasswordField;
import javax.swing.JProgressBar;
import javax.swing.JSpinner;
import javax.swing.SpinnerNumberModel;
import javax.swing.SwingUtilities;
import javax.swing.text.JTextComponent;

final class Snap {
    static final int NAME_OWN = 0;
    static final int NAME_LABELLED = 1;
    static final int NAME_NONE = 3;

    static final int FLAG_TOP_LEVEL = 1;
    static final int FLAG_IN_MULTISELECT = 2;
    static final int FLAG_HAS_TEXT = 4;
    static final int FLAG_PROTECTED = 8;

    private final Swing swing;
    private final Nodes nodes;

    Snap(Swing swing) {
        this.swing = swing;
        this.nodes = swing.nodes;
    }

    void write(Node node, Wire.Out out) {
        int role = Roles.of(node);
        long states = swing.states(node, role);
        Component component = node.component();
        AccessibleContext context = node.context;

        int[] source = {NAME_OWN};
        String name = name(node, role, source);
        String description = Names.description(context);
        // A button drawn as a picture alone is called by what its tool tip says.
        if (name.isEmpty() && !description.isEmpty() && (role == Kind.BUTTON || role == Kind.TOGGLE_BUTTON || role == Kind.IMAGE)) {
            name = description;
            description = "";
        }
        if (description.equals(name) || (Kind.isText(role) && Names.isContentType(description))) {
            description = "";
        }
        // The keyboard left on a part of a window that has no name and only tells something (the page of a
        // wizard that says what went wrong, with nothing to fill in): what it tells is what is there to say.
        // A dialog says its words itself as it opens.
        if (name.isEmpty() && description.isEmpty() && node.whole() && component instanceof javax.swing.JComponent
                && !(SwingUtilities.getWindowAncestor(component) instanceof java.awt.Dialog)
                && !(component instanceof javax.swing.text.JTextComponent) && component.isFocusOwner()
                && (component instanceof javax.swing.JPanel || component instanceof javax.swing.JRootPane || component instanceof javax.swing.JLayeredPane)) {
            description = swing.reads.dialogText(node);
        }
        if (name.isEmpty()) {
            source[0] = NAME_NONE;
        }

        out.object(node.ref);
        out.u8(role);
        out.i64(states);
        out.text(name);
        out.u8(source[0]);
        out.text(description);
        value(node, role, out);

        int level = 0;
        int position = 0;
        int size = 0;
        if (!node.whole() && node.above != null) {
            int index = node.ref.path[node.ref.path.length - 1];
            if (role == Kind.TREE_ITEM) {
                level = node.ref.path.length;
            }
            if (role == Kind.TREE_ITEM || role == Kind.LIST_ITEM || role == Kind.TAB) {
                position = index + 1;
                size = Math.max(position, count(node.above));
            }
        } else if (role == Kind.RADIO_BUTTON && component instanceof AbstractButton) {
            int[] place = inGroup((AbstractButton) component);
            position = place[0];
            size = place[1];
        }
        out.u16(level);
        out.i32(position).i32(size);
        out.i32(context == null ? 0 : count(context));

        Node parent = nodes.parent(node);
        out.object(parent == null ? (component instanceof Window ? Ref.APPLICATION : null) : parent.ref);

        int flags = 0;
        if (component instanceof Window) {
            flags |= FLAG_TOP_LEVEL;
        }
        if (!node.whole() && node.owner.getAccessibleContext() != null && Roles.has(node.owner.getAccessibleContext(), AccessibleState.MULTISELECTABLE)) {
            flags |= FLAG_IN_MULTISELECT;
        }
        if (Texts.has(node, role)) {
            flags |= FLAG_HAS_TEXT;
        }
        if (role == Kind.PASSWORD_ENTRY || component instanceof JPasswordField) {
            flags |= FLAG_PROTECTED;
        }
        out.u8(flags);
        out.text(Names.shortcut(node));
        out.text("");
    }

    private static int count(AccessibleContext context) {
        try {
            return Math.max(0, context.getAccessibleChildrenCount());
        } catch (RuntimeException e) {
            return 0;
        }
    }

    private String name(Node node, int role, int[] source) {
        Component component = node.component();
        String name = Names.said(node.context);
        if (name.isEmpty() && component instanceof Frame) {
            name = Names.plain(((Frame) component).getTitle());
        }
        if (name.isEmpty() && component instanceof Dialog) {
            name = Names.plain(((Dialog) component).getTitle());
        }
        if (name.isEmpty() && !node.whole()) {
            name = Names.ofModel(node);
        }
        if (name.isEmpty() && component != null && labelled(role)) {
            name = Names.labelBefore(component);
            if (!name.isEmpty()) {
                source[0] = NAME_LABELLED;
            }
        }
        return name;
    }

    /** The kinds of object that a label standing before them names. */
    private static boolean labelled(int role) {
        switch (role) {
            case Kind.ENTRY:
            case Kind.PASSWORD_ENTRY:
            case Kind.TEXT:
            case Kind.COMBO_BOX:
            case Kind.SPIN_BUTTON:
            case Kind.SLIDER:
            case Kind.LIST:
            case Kind.TREE:
            case Kind.TABLE:
            case Kind.PROGRESS_BAR:
                return true;
            default:
                return false;
        }
    }

    static void value(Node node, int role, Wire.Out out) {
        Component component = node.component();
        boolean ranged = role == Kind.SLIDER || role == Kind.SCROLL_BAR || role == Kind.PROGRESS_BAR || role == Kind.SPIN_BUTTON || role == Kind.LEVEL_BAR;
        Number current = null;
        Number minimum = null;
        Number maximum = null;
        String text = "";
        try {
            if (ranged && node.context != null) {
                AccessibleValue value = node.context.getAccessibleValue();
                if (value != null) {
                    current = value.getCurrentAccessibleValue();
                    minimum = value.getMinimumAccessibleValue();
                    maximum = value.getMaximumAccessibleValue();
                }
            }
            if (component instanceof JProgressBar) {
                JProgressBar bar = (JProgressBar) component;
                if (bar.isIndeterminate()) {
                    current = null;
                } else if (bar.isStringPainted() && bar.getString() != null) {
                    text = Names.plain(bar.getString());
                }
            } else if (spinnerOf(component) != null) {
                JSpinner spinner = spinnerOf(component);
                Object shown = spinner.getValue();
                text = shown == null ? "" : Names.plain(String.valueOf(shown));
                JComponent editor = spinner.getEditor();
                if (editor instanceof JSpinner.DefaultEditor) {
                    text = Names.plain(((JSpinner.DefaultEditor) editor).getTextField().getText());
                }
                if (spinner.getModel() instanceof SpinnerNumberModel) {
                    SpinnerNumberModel numbers = (SpinnerNumberModel) spinner.getModel();
                    current = numbers.getNumber();
                    minimum = numbers.getMinimum() instanceof Number ? (Number) numbers.getMinimum() : null;
                    maximum = numbers.getMaximum() instanceof Number ? (Number) numbers.getMaximum() : null;
                }
            } else if (role == Kind.COMBO_BOX) {
                text = chosen(node);
            }
        } catch (RuntimeException ignored) {
            // No value.
        }
        int flags = (current != null ? 1 : 0) | (!text.isEmpty() ? 2 : 0);
        out.u8(flags);
        if (current != null) {
            out.f64(current.doubleValue());
            out.f64(minimum == null ? 0 : minimum.doubleValue());
            out.f64(maximum == null ? 0 : maximum.doubleValue());
        }
        if (!text.isEmpty()) {
            out.text(text);
        }
    }

    /** The spinner a component is, or is the field of. */
    private static JSpinner spinnerOf(Component component) {
        if (component instanceof JSpinner) {
            return (JSpinner) component;
        }
        return component instanceof JTextComponent ? (JSpinner) SwingUtilities.getAncestorOfClass(JSpinner.class, component) : null;
    }

    /** What a combo box shows as its choice. */
    private static String chosen(Node node) {
        Component component = node.component();
        if (component instanceof JComboBox) {
            JComboBox<?> box = (JComboBox<?>) component;
            if (box.isEditable() && box.getEditor() != null && box.getEditor().getEditorComponent() instanceof JTextComponent) {
                JTextComponent editor = (JTextComponent) box.getEditor().getEditorComponent();
                return editor instanceof JPasswordField ? "" : Names.plain(editor.getText());
            }
        }
        if (node.context != null) {
            AccessibleSelection selection = node.context.getAccessibleSelection();
            if (selection != null && selection.getAccessibleSelectionCount() > 0) {
                Accessible item = selection.getAccessibleSelection(0);
                String name = item == null ? "" : Names.said(item.getAccessibleContext());
                if (!name.isEmpty()) {
                    return name;
                }
            }
        }
        if (component instanceof JComboBox) {
            JComboBox<?> box = (JComboBox<?>) component;
            Object item = box.getSelectedItem();
            if (item == null) {
                return "";
            }
            // What the box draws for its choice, in the list it opens.
            javax.accessibility.Accessible popup = box.getUI() == null ? null : box.getUI().getAccessibleChild(box, 0);
            if (popup instanceof javax.swing.plaf.basic.ComboPopup) {
                return Names.inList(((javax.swing.plaf.basic.ComboPopup) popup).getList(), item, -1);
            }
            return Names.plain(String.valueOf(item));
        }
        return "";
    }

    /** Where a radio button stands among the buttons of its group: its place from 1 and how many; zeros for none. */
    private static int[] inGroup(AbstractButton button) {
        int[] place = {0, 0};
        try {
            ButtonModel model = button.getModel();
            ButtonGroup group = model instanceof DefaultButtonModel ? ((DefaultButtonModel) model).getGroup() : null;
            if (group == null) {
                return place;
            }
            int at = 0;
            for (Enumeration<AbstractButton> all = group.getElements(); all.hasMoreElements();) {
                at++;
                if (all.nextElement() == button) {
                    place[0] = at;
                }
            }
            place[1] = place[0] == 0 ? 0 : at;
        } catch (RuntimeException ignored) {
            // No place.
        }
        return place;
    }
}
