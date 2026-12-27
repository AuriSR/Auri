// A window with an editor that is a component of the program's own, as the
// editors of large Java programs are: no text component of Swing, it draws
// and keeps its text itself and tells of it through the Java Accessibility
// API alone. Control+Space shows a list of completions beside the caret
// while the keyboard stays in the editor.

import java.awt.BorderLayout;
import java.awt.Color;
import java.awt.Dimension;
import java.awt.Font;
import java.awt.FontMetrics;
import java.awt.Graphics;
import java.awt.Point;
import java.awt.Rectangle;
import java.awt.event.KeyAdapter;
import java.awt.event.KeyEvent;

import javax.accessibility.Accessible;
import javax.accessibility.AccessibleContext;
import javax.accessibility.AccessibleEditableText;
import javax.accessibility.AccessibleExtendedText;
import javax.accessibility.AccessibleRole;
import javax.accessibility.AccessibleState;
import javax.accessibility.AccessibleStateSet;
import javax.accessibility.AccessibleText;
import javax.accessibility.AccessibleTextSequence;
import javax.swing.DefaultListModel;
import javax.swing.JButton;
import javax.swing.JComponent;
import javax.swing.JFrame;
import javax.swing.JList;
import javax.swing.JScrollPane;
import javax.swing.JWindow;
import javax.swing.SwingUtilities;
import javax.swing.text.AttributeSet;
import javax.swing.text.SimpleAttributeSet;

public class SwingEditor {
    static final class Editor extends JComponent implements Accessible {
        private final StringBuilder text = new StringBuilder("int total = 0;\nfor (int i = 0; i < 3; i++) {\n    System.out.\n}\n");
        private int caret = text.indexOf("out.") + 4;
        private int mark = caret;
        private JWindow popup;
        private JList<String> choices;
        private AccessibleContext context;

        Editor() {
            setFocusable(true);
            setFont(new Font(Font.MONOSPACED, Font.PLAIN, 14));
            setPreferredSize(new Dimension(480, 200));
            addKeyListener(new KeyAdapter() {
                @Override
                public void keyPressed(KeyEvent e) {
                    pressed(e);
                }

                @Override
                public void keyTyped(KeyEvent e) {
                    char c = e.getKeyChar();
                    if (c >= ' ' && c != 127 && !e.isControlDown() && !e.isAltDown()) {
                        insert(String.valueOf(c));
                    }
                }
            });
        }

        private void moved(int to, boolean select) {
            int before = caret;
            caret = Math.max(0, Math.min(to, text.length()));
            if (!select) {
                mark = caret;
            }
            if (before != caret) {
                getAccessibleContext().firePropertyChange(AccessibleContext.ACCESSIBLE_CARET_PROPERTY, Integer.valueOf(before), Integer.valueOf(caret));
            }
            if (mark != caret) {
                getAccessibleContext().firePropertyChange(AccessibleContext.ACCESSIBLE_SELECTION_PROPERTY, null, text.substring(Math.min(mark, caret), Math.max(mark, caret)));
            }
            repaint();
        }

        private void insert(String put) {
            text.insert(caret, put);
            getAccessibleContext().firePropertyChange(AccessibleContext.ACCESSIBLE_TEXT_PROPERTY, null, Integer.valueOf(caret));
            moved(caret + put.length(), false);
        }

        private int lineStart(int at) {
            return text.lastIndexOf("\n", at - 1) + 1;
        }

        private int lineEnd(int at) {
            int end = text.indexOf("\n", at);
            return end < 0 ? text.length() : end;
        }

        private void pressed(KeyEvent e) {
            boolean listed = popup != null && popup.isVisible();
            switch (e.getKeyCode()) {
                case KeyEvent.VK_LEFT:
                    moved(caret - 1, e.isShiftDown());
                    break;
                case KeyEvent.VK_RIGHT:
                    moved(caret + 1, e.isShiftDown());
                    break;
                case KeyEvent.VK_HOME:
                    moved(lineStart(caret), e.isShiftDown());
                    break;
                case KeyEvent.VK_END:
                    moved(lineEnd(caret), e.isShiftDown());
                    break;
                case KeyEvent.VK_UP:
                    if (listed) {
                        choices.setSelectedIndex(Math.max(0, choices.getSelectedIndex() - 1));
                    } else {
                        int start = lineStart(caret);
                        moved(start == 0 ? 0 : Math.min(lineStart(start - 1) + (caret - start), start - 1), e.isShiftDown());
                    }
                    break;
                case KeyEvent.VK_DOWN:
                    if (listed) {
                        choices.setSelectedIndex(Math.min(choices.getModel().getSize() - 1, choices.getSelectedIndex() + 1));
                    } else {
                        int end = lineEnd(caret);
                        moved(end >= text.length() ? text.length() : Math.min(end + 1 + (caret - lineStart(caret)), lineEnd(end + 1)), e.isShiftDown());
                    }
                    break;
                case KeyEvent.VK_BACK_SPACE:
                    if (caret > 0) {
                        text.deleteCharAt(caret - 1);
                        getAccessibleContext().firePropertyChange(AccessibleContext.ACCESSIBLE_TEXT_PROPERTY, null, Integer.valueOf(caret - 1));
                        moved(caret - 1, false);
                    }
                    break;
                case KeyEvent.VK_ENTER:
                    if (listed) {
                        String chosen = choices.getSelectedValue();
                        popup.setVisible(false);
                        if (chosen != null) {
                            insert(chosen);
                        }
                    } else {
                        insert("\n");
                    }
                    break;
                case KeyEvent.VK_ESCAPE:
                    if (listed) {
                        popup.setVisible(false);
                    }
                    break;
                case KeyEvent.VK_SPACE:
                    if (e.isControlDown()) {
                        complete();
                    }
                    break;
                default:
                    break;
            }
        }

        private void complete() {
            if (popup == null) {
                DefaultListModel<String> model = new DefaultListModel<String>();
                model.addElement("print");
                model.addElement("printf");
                model.addElement("println");
                choices = new JList<String>(model);
                choices.setFocusable(false);
                popup = new JWindow(SwingUtilities.getWindowAncestor(this));
                popup.setFocusableWindowState(false);
                popup.add(new JScrollPane(choices));
                popup.setSize(160, 80);
            }
            Point at = getLocationOnScreen();
            Rectangle place = placeOf(caret);
            popup.setLocation(at.x + place.x, at.y + place.y + place.height);
            choices.setSelectedIndex(0);
            popup.setVisible(true);
        }

        private Rectangle placeOf(int index) {
            FontMetrics metrics = getFontMetrics(getFont());
            int start = lineStart(index);
            int line = 0;
            for (int i = 0; i < start; i++) {
                if (text.charAt(i) == '\n') {
                    line++;
                }
            }
            return new Rectangle(4 + metrics.charWidth('m') * (index - start), 4 + line * metrics.getHeight(), metrics.charWidth('m'), metrics.getHeight());
        }

        @Override
        protected void paintComponent(Graphics g) {
            g.setColor(Color.WHITE);
            g.fillRect(0, 0, getWidth(), getHeight());
            g.setColor(Color.BLACK);
            FontMetrics metrics = g.getFontMetrics();
            int y = 4 + metrics.getAscent();
            for (String line : text.toString().split("\n", -1)) {
                g.drawString(line, 4, y);
                y += metrics.getHeight();
            }
            Rectangle at = placeOf(caret);
            g.fillRect(at.x, at.y, 2, at.height);
        }

        @Override
        public AccessibleContext getAccessibleContext() {
            if (context == null) {
                context = new Spoken();
            }
            return context;
        }

        final class Spoken extends AccessibleJComponent implements AccessibleText, AccessibleExtendedText, AccessibleEditableText {
            private static final long serialVersionUID = 1L;

            @Override
            public AccessibleRole getAccessibleRole() {
                return AccessibleRole.TEXT;
            }

            @Override
            public String getAccessibleName() {
                return "Editor for Demo.java";
            }

            @Override
            public AccessibleStateSet getAccessibleStateSet() {
                AccessibleStateSet states = super.getAccessibleStateSet();
                states.add(AccessibleState.EDITABLE);
                states.add(AccessibleState.MULTI_LINE);
                return states;
            }

            @Override
            public AccessibleText getAccessibleText() {
                return this;
            }

            @Override
            public AccessibleEditableText getAccessibleEditableText() {
                return this;
            }

            @Override
            public int getIndexAtPoint(Point p) {
                return -1;
            }

            @Override
            public Rectangle getCharacterBounds(int i) {
                return i < 0 || i > text.length() ? null : placeOf(i);
            }

            @Override
            public int getCharCount() {
                return text.length();
            }

            @Override
            public int getCaretPosition() {
                return caret;
            }

            private int[] span(int part, int index) {
                if (index < 0 || index > text.length()) {
                    return null;
                }
                if (part == AccessibleText.CHARACTER) {
                    return index >= text.length() ? null : new int[] {index, index + 1};
                }
                if (part == AccessibleExtendedText.LINE) {
                    return new int[] {lineStart(index), Math.min(text.length(), lineEnd(index) + 1)};
                }
                int start = index;
                int end = index;
                while (start > 0 && Character.isLetterOrDigit(text.charAt(start - 1))) {
                    start--;
                }
                while (end < text.length() && Character.isLetterOrDigit(text.charAt(end))) {
                    end++;
                }
                return new int[] {start, Math.max(end, Math.min(text.length(), start + 1))};
            }

            @Override
            public String getAtIndex(int part, int index) {
                int[] span = span(part, index);
                return span == null ? null : text.substring(span[0], span[1]);
            }

            @Override
            public String getAfterIndex(int part, int index) {
                int[] span = span(part, index);
                return span == null ? null : getAtIndex(part, span[1]);
            }

            @Override
            public String getBeforeIndex(int part, int index) {
                int[] span = span(part, index);
                return span == null || span[0] == 0 ? null : getAtIndex(part, span[0] - 1);
            }

            @Override
            public AttributeSet getCharacterAttribute(int i) {
                return new SimpleAttributeSet();
            }

            @Override
            public int getSelectionStart() {
                return Math.min(mark, caret);
            }

            @Override
            public int getSelectionEnd() {
                return Math.max(mark, caret);
            }

            @Override
            public String getSelectedText() {
                return mark == caret ? null : text.substring(getSelectionStart(), getSelectionEnd());
            }

            @Override
            public String getTextRange(int start, int end) {
                return text.substring(Math.max(0, start), Math.min(text.length(), end));
            }

            @Override
            public AccessibleTextSequence getTextSequenceAt(int part, int index) {
                int[] span = span(part, index);
                return span == null ? null : new AccessibleTextSequence(span[0], span[1], text.substring(span[0], span[1]));
            }

            @Override
            public AccessibleTextSequence getTextSequenceAfter(int part, int index) {
                int[] span = span(part, index);
                return span == null ? null : getTextSequenceAt(part, span[1]);
            }

            @Override
            public AccessibleTextSequence getTextSequenceBefore(int part, int index) {
                int[] span = span(part, index);
                return span == null || span[0] == 0 ? null : getTextSequenceAt(part, span[0] - 1);
            }

            @Override
            public Rectangle getTextBounds(int start, int end) {
                return placeOf(start).union(placeOf(Math.max(start, end - 1)));
            }

            @Override
            public void setTextContents(String s) {
                text.setLength(0);
                text.append(s);
                firePropertyChange(AccessibleContext.ACCESSIBLE_TEXT_PROPERTY, null, Integer.valueOf(0));
                moved(0, false);
            }

            @Override
            public void insertTextAtIndex(int index, String s) {
                text.insert(Math.max(0, Math.min(index, text.length())), s);
                firePropertyChange(AccessibleContext.ACCESSIBLE_TEXT_PROPERTY, null, Integer.valueOf(index));
                repaint();
            }

            @Override
            public void delete(int start, int end) {
                text.delete(start, end);
                firePropertyChange(AccessibleContext.ACCESSIBLE_TEXT_PROPERTY, null, Integer.valueOf(start));
                repaint();
            }

            @Override
            public void cut(int start, int end) {
                delete(start, end);
            }

            @Override
            public void paste(int start) {
            }

            @Override
            public void replaceText(int start, int end, String s) {
                text.replace(start, end, s);
                firePropertyChange(AccessibleContext.ACCESSIBLE_TEXT_PROPERTY, null, Integer.valueOf(start));
                repaint();
            }

            @Override
            public void selectText(int start, int end) {
                mark = start;
                moved(end, true);
            }

            @Override
            public void setAttributes(int start, int end, AttributeSet as) {
            }
        }
    }

    public static void main(String[] args) {
        SwingUtilities.invokeLater(new Runnable() {
            @Override
            public void run() {
                JFrame frame = new JFrame("Swing Editor");
                frame.setDefaultCloseOperation(JFrame.EXIT_ON_CLOSE);
                Editor editor = new Editor();
                frame.add(editor, BorderLayout.CENTER);
                frame.add(new JButton("Run"), BorderLayout.SOUTH);
                frame.pack();
                frame.setVisible(true);
                editor.requestFocusInWindow();
            }
        });
    }
}
