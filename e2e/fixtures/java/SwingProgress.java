// A window with a button that starts work, and a progress bar that fills
// while the keyboard stays on the button.

import java.awt.FlowLayout;
import java.awt.event.ActionEvent;
import java.awt.event.ActionListener;

import javax.swing.JButton;
import javax.swing.JFrame;
import javax.swing.JLabel;
import javax.swing.JProgressBar;
import javax.swing.SwingUtilities;
import javax.swing.Timer;

public class SwingProgress {
    public static void main(String[] args) {
        SwingUtilities.invokeLater(new Runnable() {
            @Override
            public void run() {
                JFrame frame = new JFrame("Swing Progress");
                frame.setDefaultCloseOperation(JFrame.EXIT_ON_CLOSE);
                frame.setLayout(new FlowLayout());
                final JProgressBar bar = new JProgressBar(0, 100);
                JLabel label = new JLabel("Copying:");
                label.setLabelFor(bar);
                JButton start = new JButton("Start");
                start.addActionListener(new ActionListener() {
                    @Override
                    public void actionPerformed(ActionEvent e) {
                        bar.setValue(0);
                        final Timer timer = new Timer(400, null);
                        timer.addActionListener(new ActionListener() {
                            @Override
                            public void actionPerformed(ActionEvent tick) {
                                bar.setValue(Math.min(100, bar.getValue() + 25));
                                if (bar.getValue() >= 100) {
                                    timer.stop();
                                }
                            }
                        });
                        timer.start();
                    }
                });
                frame.add(start);
                frame.add(label);
                frame.add(bar);
                frame.pack();
                frame.setVisible(true);
            }
        });
    }
}
