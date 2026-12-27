// A JavaFX window with a button that starts work, and a progress bar that
// fills while the keyboard stays on the button.

import javafx.animation.KeyFrame;
import javafx.animation.Timeline;
import javafx.application.Application;
import javafx.scene.Scene;
import javafx.scene.control.Button;
import javafx.scene.control.Label;
import javafx.scene.control.ProgressBar;
import javafx.scene.layout.HBox;
import javafx.stage.Stage;
import javafx.util.Duration;

public class FxProgress extends Application {
    @Override
    public void start(Stage stage) {
        final ProgressBar bar = new ProgressBar(0);
        Label label = new Label("Copying:");
        label.setLabelFor(bar);
        Button start = new Button("Start");
        start.setOnAction(pressed -> {
            bar.setProgress(0);
            Timeline work = new Timeline(new KeyFrame(Duration.millis(400), tick -> bar.setProgress(Math.min(1.0, bar.getProgress() + 0.25))));
            work.setCycleCount(4);
            work.play();
        });
        stage.setTitle("FX Progress");
        stage.setScene(new Scene(new HBox(8, start, label, bar), 420, 80));
        stage.show();
        start.requestFocus();
    }

    public static void main(String[] args) {
        launch(args);
    }
}
