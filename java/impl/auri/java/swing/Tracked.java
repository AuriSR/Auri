// What is listened to on one Swing object while Auri follows it: the object
// the keyboard is on, and one more that Auri asked for. Everything here runs
// on Swing's own thread, and tells Auri without ever waiting for it.
//
// A text component of Swing's is followed by its caret and its document,
// which say exactly what was typed and what was taken out; what the Java
// Accessibility API tells of a text is only that it changed somewhere. A
// component that keeps its text elsewhere tells through that API, and what
// changed is found by comparing with what the text was.
package auri.java.swing;

import auri.java.Ask;
import auri.java.Kind;
import auri.java.Link;
import auri.java.Ref;
import auri.java.Wire;

import java.awt.Component;
import java.awt.EventQueue;
import java.awt.event.ItemEvent;
import java.awt.event.ItemListener;
import java.beans.PropertyChangeEvent;
import java.beans.PropertyChangeListener;

import javax.accessibility.Accessible;
import javax.accessibility.AccessibleContext;
import javax.swing.JComboBox;
import javax.swing.JList;
import javax.swing.JSpinner;
import javax.swing.JTabbedPane;
import javax.swing.JTable;
import javax.swing.JTree;
import javax.swing.SwingUtilities;
import javax.swing.event.CaretEvent;
import javax.swing.event.CaretListener;
import javax.swing.event.ChangeEvent;
import javax.swing.event.ChangeListener;
import javax.swing.event.DocumentEvent;
import javax.swing.event.DocumentListener;
import javax.swing.event.ListSelectionEvent;
import javax.swing.event.ListSelectionListener;
import javax.swing.event.PopupMenuEvent;
import javax.swing.event.PopupMenuListener;
import javax.swing.event.TreeSelectionEvent;
import javax.swing.event.TreeSelectionListener;
import javax.swing.text.BadLocationException;
import javax.swing.text.Document;
import javax.swing.text.JTextComponent;

final class Tracked
        implements PropertyChangeListener, CaretListener, DocumentListener, ListSelectionListener, TreeSelectionListener, ChangeListener, ItemListener, PopupMenuListener {
    /** A text longer than this is not kept to tell what was taken out of it. */
    private static final int MOST_KEPT = 2_000_000;
    /** What was put in or taken out is told when it is no longer than this (Auri carries no more). */
    private static final int MOST_TOLD = 64;
    /** A text that is not Swing's is kept whole up to this length; of a longer one, this much on either side of the caret. */
    private static final int MOST_WHOLE = 32_768;
    private static final int AROUND = 8_192;

    private final Swing swing;
    final Node node;
    private final int role;
    private final JTextComponent text;
    private final boolean secret;
    private Document document;
    /** The text of a Swing document as it is, kept in step with it to tell what a change took out; null when it is not kept. */
    private StringBuilder mirror;
    /** Of a text that is not Swing's: the part around the caret as it was, where it starts, and how long the whole was. */
    private String kept;
    private int keptStart;
    private int keptLength;
    private final Object texts = new Object();
    private boolean selected;
    private boolean itemComing;
    private boolean removed;
    private final ItemWatch items;
    /** The spinner the text is the field of. */
    private JSpinner spinner;

    Tracked(Swing swing, Node node) {
        this.swing = swing;
        this.node = node;
        this.items = new ItemWatch(swing, node);
        this.role = Roles.of(node);
        this.text = Texts.swing(node);
        this.secret = Texts.secret(node);
    }

    void attach() {
        try {
            if (node.context != null) {
                node.context.addPropertyChangeListener(this);
            }
            Component c = node.component();
            if (text != null) {
                text.addCaretListener(this);
                text.addPropertyChangeListener("document", this);
                follow(text.getDocument());
                selected = text.getSelectionStart() != text.getSelectionEnd();
            } else if (Texts.has(node, role) && !secret) {
                keep();
            }
            items.attach();
            if (c instanceof JList) {
                ((JList<?>) c).addListSelectionListener(this);
            } else if (c instanceof JTree) {
                ((JTree) c).addTreeSelectionListener(this);
            } else if (c instanceof JTable) {
                ((JTable) c).getSelectionModel().addListSelectionListener(this);
                ((JTable) c).getColumnModel().getSelectionModel().addListSelectionListener(this);
            } else if (c instanceof JTabbedPane) {
                ((JTabbedPane) c).addChangeListener(this);
            } else if (c instanceof JComboBox) {
                ((JComboBox<?>) c).addItemListener(this);
                ((JComboBox<?>) c).addPopupMenuListener(this);
            }
            spinner = text == null ? null : (JSpinner) SwingUtilities.getAncestorOfClass(JSpinner.class, text);
            if (spinner != null) {
                spinner.addChangeListener(this);
            }
        } catch (RuntimeException | LinkageError | AssertionError ignored) {
            // Followed as far as it lets itself be.
        }
    }

    void detach() {
        removed = true;
        try {
            if (node.context != null) {
                node.context.removePropertyChangeListener(this);
            }
            Component c = node.component();
            if (text != null) {
                text.removeCaretListener(this);
                text.removePropertyChangeListener("document", this);
                follow(null);
            }
            items.detach();
            if (c instanceof JList) {
                ((JList<?>) c).removeListSelectionListener(this);
            } else if (c instanceof JTree) {
                ((JTree) c).removeTreeSelectionListener(this);
            } else if (c instanceof JTable) {
                ((JTable) c).getSelectionModel().removeListSelectionListener(this);
                ((JTable) c).getColumnModel().getSelectionModel().removeListSelectionListener(this);
            } else if (c instanceof JTabbedPane) {
                ((JTabbedPane) c).removeChangeListener(this);
            } else if (c instanceof JComboBox) {
                ((JComboBox<?>) c).removeItemListener(this);
                ((JComboBox<?>) c).removePopupMenuListener(this);
            }
            if (spinner != null) {
                spinner.removeChangeListener(this);
                spinner = null;
            }
        } catch (RuntimeException | LinkageError | AssertionError ignored) {
            // Gone with the component.
        }
        kept = null;
        mirror = null;
    }

    private void follow(Document next) {
        synchronized (texts) {
            if (document != null) {
                document.removeDocumentListener(this);
            }
            document = next;
            mirror = null;
            if (next != null) {
                next.addDocumentListener(this);
                copy(next);
            }
        }
    }

    /** Keep the text of a Swing document as it is now, when it is short enough and no secret. */
    private void copy(Document from) {
        mirror = null;
        if (secret) {
            return;
        }
        try {
            int length = from.getLength();
            if (length <= MOST_KEPT) {
                mirror = new StringBuilder(length + 64).append(from.getText(0, length));
            }
        } catch (BadLocationException | RuntimeException | LinkageError | AssertionError ignored) {
            // Not kept.
        }
    }

    /**
     * Keep a text that is not Swing's as it is now: all of a short one, of a long one what is around the
     * caret, where the user writes.
     */
    private void keep() {
        kept = null;
        if (secret) {
            return;
        }
        try {
            int length = Texts.length(node);
            keptLength = length;
            if (length <= MOST_WHOLE) {
                keptStart = 0;
                kept = Texts.range(node, 0, length);
            } else {
                int caret = Math.max(0, Math.min(Texts.caret(node), length));
                keptStart = Math.max(0, caret - AROUND);
                kept = Texts.range(node, keptStart, Math.min(length, caret + AROUND));
            }
        } catch (Link.Unsupported | RuntimeException | LinkageError | AssertionError ignored) {
            // Not kept.
        }
    }

    private Wire.Out about() {
        return new Wire.Out().object(node.ref);
    }

    // The caret and the selection of a Swing text component.
    @Override
    public void caretUpdate(CaretEvent e) {
        if (removed) {
            return;
        }
        try {
            swing.tell(Ask.CARET_MOVED, about().i32(e.getDot()));
            boolean now = e.getDot() != e.getMark();
            if (now || selected) {
                swing.tell(Ask.SELECTION_CHANGED, about());
            }
            selected = now;
        } catch (RuntimeException | LinkageError | AssertionError ignored) {
            // Not told.
        }
    }

    // A document tells of its changes on the thread that makes them, which need not be Swing's own.
    @Override
    public void insertUpdate(DocumentEvent e) {
        if (removed) {
            return;
        }
        try {
            synchronized (texts) {
                int at = e.getOffset();
                int length = e.getLength();
                String put = "";
                if (!secret && (mirror != null || length <= MOST_TOLD)) {
                    try {
                        put = e.getDocument().getText(at, length);
                    } catch (BadLocationException ignored) {
                        // Told without what it was.
                        mirror = null;
                    }
                }
                if (mirror != null) {
                    if (at < 0 || at > mirror.length() || put.length() != length || mirror.length() + length > MOST_KEPT) {
                        mirror = null;
                    } else {
                        mirror.insert(at, put);
                    }
                }
                swing.popups.typed();
                swing.tell(Ask.TEXT_INSERTED, about().i32(at).i32(length).text(length <= MOST_TOLD ? put : ""));
            }
        } catch (RuntimeException | LinkageError | AssertionError ignored) {
            // Not told.
        }
    }

    @Override
    public void removeUpdate(DocumentEvent e) {
        if (removed) {
            return;
        }
        try {
            synchronized (texts) {
                String taken = "";
                int from = e.getOffset();
                int to = from + e.getLength();
                if (mirror != null) {
                    if (from < 0 || to > mirror.length()) {
                        // Out of step: kept anew, from what the document is now.
                        copy(e.getDocument());
                    } else {
                        if (e.getLength() <= MOST_TOLD) {
                            taken = mirror.substring(from, to);
                        }
                        mirror.delete(from, to);
                    }
                } else if (!secret && e.getDocument().getLength() <= MOST_KEPT) {
                    // A document that was too long to keep is short enough again.
                    copy(e.getDocument());
                }
                swing.tell(Ask.TEXT_DELETED, about().i32(from).i32(e.getLength()).text(taken));
            }
        } catch (RuntimeException | LinkageError | AssertionError ignored) {
            // Not told.
        }
    }

    @Override
    public void changedUpdate(DocumentEvent e) {
        // How it is written changed, not what.
    }

    // What the Java Accessibility API tells of the object.
    @Override
    public void propertyChange(PropertyChangeEvent e) {
        if (removed) {
            return;
        }
        String what = e.getPropertyName();
        if (what == null) {
            return;
        }
        try {
            if (e.getSource() == text && what.equals("document")) {
                follow(text.getDocument());
                swing.tell(Ask.CHANGED, about());
            } else if (what.equals(AccessibleContext.ACCESSIBLE_CARET_PROPERTY)) {
                if (text == null && e.getNewValue() instanceof Integer) {
                    swing.tell(Ask.CARET_MOVED, about().i32((Integer) e.getNewValue()));
                }
            } else if (what.equals(AccessibleContext.ACCESSIBLE_TEXT_PROPERTY)) {
                if (text == null) {
                    compared();
                }
            } else if (node.component() instanceof JComboBox && (what.equals(AccessibleContext.ACCESSIBLE_SELECTION_PROPERTY)
                    || what.equals(AccessibleContext.ACCESSIBLE_ACTIVE_DESCENDANT_PROPERTY))) {
                // A combo box's choice is its value: told when the box says another item is chosen.
                return;
            } else if (what.equals(AccessibleContext.ACCESSIBLE_SELECTION_PROPERTY)) {
                if (Kind.isText(role)) {
                    if (text == null) {
                        swing.tell(Ask.SELECTION_CHANGED, about());
                    }
                } else if (!(node.component() instanceof JList || node.component() instanceof JTree || node.component() instanceof JTable)) {
                    swing.tell(Ask.SELECTED_CHILDREN, about());
                }
            } else if (what.equals(AccessibleContext.ACCESSIBLE_ACTIVE_DESCENDANT_PROPERTY)) {
                Component c = node.component();
                if (c instanceof JList || c instanceof JTree || c instanceof JTable) {
                    item();
                } else if (e.getNewValue() instanceof Accessible) {
                    Ref child = swing.nodes.refOf((Accessible) e.getNewValue());
                    if (child != null) {
                        swing.tell(Ask.ACTIVE_DESCENDANT, about().object(child));
                    }
                }
            } else if (what.equals(AccessibleContext.ACCESSIBLE_STATE_PROPERTY) || what.equals(AccessibleContext.ACCESSIBLE_VALUE_PROPERTY)
                    || what.equals(AccessibleContext.ACCESSIBLE_NAME_PROPERTY) || what.equals(AccessibleContext.ACCESSIBLE_DESCRIPTION_PROPERTY)) {
                swing.tell(Ask.CHANGED, about());
            }
        } catch (RuntimeException | LinkageError | AssertionError ignored) {
            // Not told.
        }
    }

    /** A text that is not Swing's changed: told by what differs from what it was. */
    private void compared() {
        String before = kept;
        int start = keptStart;
        int length = keptLength;
        String after = null;
        int now = -1;
        if (before != null) {
            try {
                now = Texts.length(node);
                // The same part of the text as was kept, longer or shorter by what the whole changed by.
                int end = start == 0 && length <= MOST_WHOLE && now <= MOST_WHOLE ? now : start + before.length() + (now - length);
                after = end < start ? null : Texts.range(node, start, Math.min(now, end));
            } catch (Link.Unsupported | RuntimeException | LinkageError | AssertionError ignored) {
                // Told that it changed.
            }
        }
        keep();
        if (before == null || after == null) {
            swing.tell(Ask.CHANGED, about());
            return;
        }
        int most = Math.min(before.length(), after.length());
        int same = 0;
        while (same < most && before.charAt(same) == after.charAt(same)) {
            same++;
        }
        int tail = 0;
        while (tail < most - same && before.charAt(before.length() - 1 - tail) == after.charAt(after.length() - 1 - tail)) {
            tail++;
        }
        int taken = before.length() - same - tail;
        int put = after.length() - same - tail;
        // A change outside what was kept shows as a part that does not fit the whole: told only that it changed.
        if (put - taken != now - length || (taken == 0 && put == 0 && now != length)) {
            swing.tell(Ask.CHANGED, about());
            return;
        }
        if (taken > 0) {
            swing.tell(Ask.TEXT_DELETED, about().i32(start + same).i32(taken).text(taken <= MOST_TOLD ? before.substring(same, same + taken) : ""));
        }
        if (put > 0) {
            swing.popups.typed();
            swing.tell(Ask.TEXT_INSERTED, about().i32(start + same).i32(put).text(put <= MOST_TOLD ? after.substring(same, same + put) : ""));
        }
    }

    // The item the user is on in a list, a tree or a table: told once for all that Swing
    // says of one move, with the item as it is when Swing has finished saying it.
    private void item() {
        if (itemComing || removed) {
            return;
        }
        itemComing = true;
        EventQueue.invokeLater(new Runnable() {
            @Override
            public void run() {
                itemComing = false;
                if (removed) {
                    return;
                }
                try {
                    Ref item = swing.items.active(node);
                    if (item != null) {
                        swing.tell(Ask.ACTIVE_DESCENDANT, about().object(item));
                    }
                } catch (RuntimeException | LinkageError | AssertionError ignored) {
                    // Not told.
                }
            }
        });
    }

    @Override
    public void valueChanged(ListSelectionEvent e) {
        item();
    }

    @Override
    public void valueChanged(TreeSelectionEvent e) {
        item();
    }

    /** Another tab of a tabbed pane was chosen, or a spinner stepped. */
    @Override
    public void stateChanged(ChangeEvent e) {
        if (removed) {
            return;
        }
        if (node.component() instanceof JTabbedPane) {
            swing.watch.tabChosen((JTabbedPane) node.component());
        } else if (e.getSource() == spinner) {
            later(Ask.CHANGED);
        }
    }

    /** Tell of the object once Swing has finished what it is doing: it is asked about as it is then. */
    private void later(final int what) {
        EventQueue.invokeLater(new Runnable() {
            @Override
            public void run() {
                try {
                    if (!removed) {
                        swing.tell(what, about());
                    }
                } catch (RuntimeException | LinkageError | AssertionError ignored) {
                    // Not told.
                }
            }
        });
    }

    // The list of a combo box opened or closed.
    @Override
    public void popupMenuWillBecomeVisible(PopupMenuEvent e) {
        later(Ask.CHANGED);
    }

    @Override
    public void popupMenuWillBecomeInvisible(PopupMenuEvent e) {
        later(Ask.CHANGED);
    }

    @Override
    public void popupMenuCanceled(PopupMenuEvent e) {
        // Told when it closes.
    }

    /** Another item of a combo box was chosen. */
    @Override
    public void itemStateChanged(ItemEvent e) {
        if (!removed && e.getStateChange() == ItemEvent.SELECTED) {
            swing.tell(Ask.CHANGED, about());
        }
    }
}
