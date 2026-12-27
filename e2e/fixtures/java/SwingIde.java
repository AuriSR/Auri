// A Swing window that does what large Java programs do with components of
// their own, for Auri's end-to-end tests of Java programs (e2e/run_java.sh):
// menu items all made from the class of a checked one, a combo box whose
// model holds objects not meant to be read, a list of completions that takes
// the keyboard from the text it is shown beside, a warning in a dialog of the
// program's own with a "don't show again" box, and a page that only tells
// what went wrong, with the keyboard on it.
import java.awt.BorderLayout;
import java.awt.Component;
import java.awt.FlowLayout;
import java.awt.GridLayout;
import java.awt.Point;
import java.awt.event.ActionEvent;
import java.awt.event.KeyAdapter;
import java.awt.event.KeyEvent;

import javax.accessibility.AccessibleContext;
import javax.accessibility.AccessibleRole;
import javax.swing.BorderFactory;
import javax.swing.BoxLayout;
import javax.swing.DefaultListModel;
import javax.swing.JButton;
import javax.swing.JCheckBox;
import javax.swing.JCheckBoxMenuItem;
import javax.swing.JComboBox;
import javax.swing.JDialog;
import javax.swing.JFrame;
import javax.swing.JLabel;
import javax.swing.JList;
import javax.swing.JMenu;
import javax.swing.JMenuBar;
import javax.swing.JPanel;
import javax.swing.JScrollPane;
import javax.swing.JTextField;
import javax.swing.JWindow;
import javax.swing.ListCellRenderer;
import javax.swing.SwingUtilities;
import javax.swing.event.DocumentEvent;
import javax.swing.event.DocumentListener;

public final class SwingIde {
    private static final String[] WORDS = {"name", "names", "namespace", "narrow"};

    /** What the model of the combo box holds: its text is for the program, not for the user. */
    private static final class Theme {
        final String shown;

        Theme(String shown) {
            this.shown = shown;
        }

        @Override
        public String toString() {
            return "ThemeReference(name=" + shown + ", id=" + shown.toLowerCase() + ")";
        }
    }

    /** An item of a menu made from the class of a checked one, which says what it is. */
    private static final class Item extends JCheckBoxMenuItem {
        private final boolean toggles;

        Item(String text, boolean toggles) {
            super(text);
            this.toggles = toggles;
        }

        @Override
        public AccessibleContext getAccessibleContext() {
            if (accessibleContext == null) {
                accessibleContext = new AccessibleJCheckBoxMenuItem() {
                    @Override
                    public AccessibleRole getAccessibleRole() {
                        return toggles ? AccessibleRole.CHECK_BOX : AccessibleRole.MENU_ITEM;
                    }
                };
            }
            return accessibleContext;
        }
    }

    public static void main(String[] args) {
        SwingUtilities.invokeLater(SwingIde::show);
    }

    private static void show() {
        final JFrame frame = new JFrame("Swing Ide");
        frame.setDefaultCloseOperation(JFrame.EXIT_ON_CLOSE);

        JMenuBar bar = new JMenuBar();
        JMenu tools = new JMenu("Tools");
        tools.setMnemonic(KeyEvent.VK_T);
        tools.add(new Item("Build", false));
        tools.add(new Item("Word wrap", true));
        tools.add(new Item("Clean", false));
        bar.add(tools);
        frame.setJMenuBar(bar);

        final JPanel form = new JPanel(new GridLayout(0, 2, 6, 6));
        form.setBorder(BorderFactory.createEmptyBorder(10, 10, 10, 10));

        final JTextField name = new JTextField(16);
        JLabel nameLabel = new JLabel("Name:");
        nameLabel.setLabelFor(name);
        form.add(nameLabel);
        form.add(name);
        completions(frame, name);

        JComboBox<Theme> theme = new JComboBox<Theme>(new Theme[] {new Theme("Light"), new Theme("Dark"), new Theme("High contrast")});
        theme.setRenderer(new ListCellRenderer<Theme>() {
            private final JPanel drawn = new JPanel(new FlowLayout(FlowLayout.LEFT, 2, 0));
            private final JLabel words = new JLabel();

            {
                drawn.add(words);
            }

            @Override
            public Component getListCellRendererComponent(JList<? extends Theme> list, Theme value, int index, boolean selected, boolean focused) {
                words.setText(value == null ? "" : value.shown);
                return drawn;
            }
        });
        JLabel themeLabel = new JLabel("Theme:");
        themeLabel.setLabelFor(theme);
        form.add(themeLabel);
        form.add(theme);

        JButton check = new JButton("Check");
        check.addActionListener((ActionEvent e) -> warn(frame));
        form.add(check);
        JButton start = new JButton("Start");
        start.addActionListener((ActionEvent e) -> failed(frame));
        form.add(start);

        frame.getContentPane().add(form, BorderLayout.CENTER);
        frame.pack();
        frame.setLocation(80, 80);
        frame.setVisible(true);
        name.requestFocusInWindow();
    }

    /** A list of words in a window of its own, which takes the keyboard while it shows and sends what is typed on to the text. */
    private static void completions(final JFrame frame, final JTextField text) {
        final DefaultListModel<String> model = new DefaultListModel<String>();
        final JList<String> list = new JList<String>(model);
        final JWindow popup = new JWindow(frame);
        popup.getContentPane().add(new JScrollPane(list));
        final boolean[] filling = {false};
        final Runnable fill = () -> {
            String typed = text.getText();
            model.clear();
            if (!typed.isEmpty()) {
                for (String word : WORDS) {
                    if (word.startsWith(typed) && !word.equals(typed)) {
                        model.addElement(word);
                    }
                }
            }
            if (model.isEmpty()) {
                popup.setVisible(false);
                text.requestFocus();
                return;
            }
            list.setSelectedIndex(0);
            if (!popup.isVisible()) {
                Point at = text.getLocationOnScreen();
                popup.setBounds(at.x, at.y + text.getHeight(), 200, 90);
                popup.setVisible(true);
            }
            list.requestFocus();
        };
        text.getDocument().addDocumentListener(new DocumentListener() {
            @Override
            public void insertUpdate(DocumentEvent e) {
                changed();
            }

            @Override
            public void removeUpdate(DocumentEvent e) {
                changed();
            }

            @Override
            public void changedUpdate(DocumentEvent e) {
            }

            private void changed() {
                if (!filling[0]) {
                    SwingUtilities.invokeLater(fill);
                }
            }
        });
        list.addKeyListener(new KeyAdapter() {
            @Override
            public void keyPressed(KeyEvent e) {
                if (e.getKeyCode() == KeyEvent.VK_ENTER && list.getSelectedValue() != null) {
                    filling[0] = true;
                    text.setText(list.getSelectedValue());
                    filling[0] = false;
                    close();
                    e.consume();
                } else if (e.getKeyCode() == KeyEvent.VK_ESCAPE) {
                    close();
                    e.consume();
                }
            }

            @Override
            public void keyTyped(KeyEvent e) {
                char typed = e.getKeyChar();
                if (typed >= ' ' && typed != KeyEvent.VK_DELETE) {
                    text.replaceSelection(String.valueOf(typed));
                    e.consume();
                }
            }

            private void close() {
                popup.setVisible(false);
                text.requestFocus();
            }
        });
    }

    /** A warning in a dialog of the program's own: its words, a box that silences it, and a button. */
    private static void warn(JFrame frame) {
        final JDialog dialog = new JDialog(frame, "Runtime warning", true);
        JPanel words = new JPanel();
        words.setLayout(new BoxLayout(words, BoxLayout.Y_AXIS));
        words.setBorder(BorderFactory.createEmptyBorder(10, 10, 10, 10));
        words.add(new JLabel("Your runtime appears to be version 21."));
        words.add(new JLabel("The program has not been tested on it."));
        words.add(new JCheckBox("Don't show again"));
        JButton ok = new JButton("OK");
        ok.addActionListener((ActionEvent e) -> dialog.dispose());
        JPanel buttons = new JPanel();
        buttons.add(ok);
        dialog.getContentPane().add(words, BorderLayout.CENTER);
        dialog.getContentPane().add(buttons, BorderLayout.SOUTH);
        dialog.getRootPane().setDefaultButton(ok);
        dialog.pack();
        dialog.setLocationRelativeTo(frame);
        dialog.setVisible(true);
    }

    /** The form gives way to a page that only tells something, and the keyboard is put on the page. */
    private static void failed(JFrame frame) {
        JPanel page = new JPanel();
        page.setLayout(new BoxLayout(page, BoxLayout.Y_AXIS));
        page.setBorder(BorderFactory.createEmptyBorder(10, 10, 10, 10));
        page.add(new JLabel("An error occurred when starting the project."));
        page.add(new JLabel("Unable to create the project: 1 error"));
        page.setFocusable(true);
        JPanel buttons = new JPanel();
        buttons.add(new JButton("Back"));
        buttons.add(new JButton("Cancel"));
        frame.getContentPane().removeAll();
        frame.getContentPane().add(page, BorderLayout.CENTER);
        frame.getContentPane().add(buttons, BorderLayout.SOUTH);
        frame.revalidate();
        frame.repaint();
        page.requestFocusInWindow();
    }
}
