// A Swing window with one of each common control, for Auri's end-to-end
// tests of Java programs (e2e/run_java.sh).
import java.awt.BorderLayout;
import java.awt.GridLayout;
import java.awt.event.ActionEvent;
import java.awt.event.KeyEvent;

import javax.swing.AbstractAction;
import javax.swing.BorderFactory;
import javax.swing.ButtonGroup;
import javax.swing.JButton;
import javax.swing.JCheckBox;
import javax.swing.JCheckBoxMenuItem;
import javax.swing.JComboBox;
import javax.swing.JFrame;
import javax.swing.JLabel;
import javax.swing.JMenu;
import javax.swing.JMenuBar;
import javax.swing.JMenuItem;
import javax.swing.JOptionPane;
import javax.swing.JPanel;
import javax.swing.JPasswordField;
import javax.swing.JRadioButton;
import javax.swing.JSlider;
import javax.swing.JSpinner;
import javax.swing.JTextField;
import javax.swing.KeyStroke;
import javax.swing.SpinnerNumberModel;
import javax.swing.SwingUtilities;

public final class SwingForm {
    public static void main(String[] args) {
        SwingUtilities.invokeLater(SwingForm::show);
    }

    private static void show() {
        final JFrame frame = new JFrame("Swing Form");
        frame.setDefaultCloseOperation(JFrame.EXIT_ON_CLOSE);

        JMenuBar bar = new JMenuBar();
        JMenu file = new JMenu("File");
        file.setMnemonic(KeyEvent.VK_F);
        JMenuItem fresh = new JMenuItem("New");
        fresh.setMnemonic(KeyEvent.VK_N);
        fresh.setAccelerator(KeyStroke.getKeyStroke(KeyEvent.VK_N, KeyEvent.CTRL_DOWN_MASK));
        file.add(fresh);
        JMenuItem open = new JMenuItem("Open...");
        open.setMnemonic(KeyEvent.VK_O);
        file.add(open);
        JCheckBoxMenuItem wrap = new JCheckBoxMenuItem("Word wrap");
        file.add(wrap);
        JMenu recent = new JMenu("Recent");
        recent.add(new JMenuItem("notes.txt"));
        recent.add(new JMenuItem("plan.txt"));
        file.add(recent);
        file.addSeparator();
        JMenuItem quit = new JMenuItem("Quit");
        quit.setEnabled(false);
        file.add(quit);
        bar.add(file);
        JMenu help = new JMenu("Help");
        help.setMnemonic(KeyEvent.VK_H);
        help.add(new JMenuItem("About"));
        bar.add(help);
        frame.setJMenuBar(bar);

        JPanel form = new JPanel(new GridLayout(0, 2, 6, 6));
        form.setBorder(BorderFactory.createEmptyBorder(8, 8, 8, 8));

        // A label that says which field it names, and one that only stands before its field.
        JLabel nameLabel = new JLabel("Name:");
        JTextField name = new JTextField("Ada", 16);
        nameLabel.setLabelFor(name);
        nameLabel.setDisplayedMnemonic(KeyEvent.VK_A);
        form.add(nameLabel);
        form.add(name);

        form.add(new JLabel("City:"));
        form.add(new JTextField(16));

        form.add(new JLabel("Password:"));
        JPasswordField password = new JPasswordField("secret", 16);
        form.add(password);

        JCheckBox news = new JCheckBox("Send me news");
        news.setMnemonic(KeyEvent.VK_S);
        form.add(news);
        JCheckBox terms = new JCheckBox("Accept the terms", true);
        form.add(terms);

        JPanel sizes = new JPanel(new GridLayout(1, 0));
        sizes.setBorder(BorderFactory.createTitledBorder("Size"));
        ButtonGroup group = new ButtonGroup();
        for (String size : new String[] {"Small", "Medium", "Large"}) {
            JRadioButton choice = new JRadioButton(size, size.equals("Medium"));
            group.add(choice);
            sizes.add(choice);
        }
        form.add(new JLabel("Choose a size"));
        form.add(sizes);

        form.add(new JLabel("Colour:"));
        form.add(new JComboBox<String>(new String[] {"Red", "Green", "Blue"}));

        form.add(new JLabel("Volume:"));
        form.add(new JSlider(0, 100, 40));

        form.add(new JLabel("Copies:"));
        form.add(new JSpinner(new SpinnerNumberModel(2, 1, 9, 1)));

        JButton save = new JButton(new AbstractAction("Save") {
            @Override
            public void actionPerformed(ActionEvent e) {
                JOptionPane.showMessageDialog(frame, "Your changes were saved.", "Saved", JOptionPane.INFORMATION_MESSAGE);
            }
        });
        save.setMnemonic(KeyEvent.VK_V);
        JButton icon = new JButton("⚙");
        icon.setText(null);
        icon.setToolTipText("Settings");
        JButton off = new JButton("Delete");
        off.setEnabled(false);
        JPanel buttons = new JPanel();
        buttons.add(save);
        buttons.add(icon);
        buttons.add(off);

        frame.getContentPane().add(form, BorderLayout.CENTER);
        frame.getContentPane().add(buttons, BorderLayout.SOUTH);
        frame.pack();
        frame.setLocation(40, 40);
        frame.setVisible(true);
        name.requestFocusInWindow();
    }
}
