// A JavaFX window with the controls of a form, for the scenarios that read
// JavaFX programs through Auri's agent.

import javafx.application.Application;
import javafx.geometry.Insets;
import javafx.scene.Scene;
import javafx.scene.control.Alert;
import javafx.scene.control.Button;
import javafx.scene.control.CheckBox;
import javafx.scene.control.CheckMenuItem;
import javafx.scene.control.ComboBox;
import javafx.scene.control.Hyperlink;
import javafx.scene.control.Label;
import javafx.scene.control.Menu;
import javafx.scene.control.MenuBar;
import javafx.scene.control.MenuItem;
import javafx.scene.control.PasswordField;
import javafx.scene.control.RadioButton;
import javafx.scene.control.Slider;
import javafx.scene.control.Spinner;
import javafx.scene.control.TextField;
import javafx.scene.control.TitledPane;
import javafx.scene.control.ToggleGroup;
import javafx.scene.control.Tooltip;
import javafx.scene.input.KeyCombination;
import javafx.scene.layout.GridPane;
import javafx.scene.layout.HBox;
import javafx.scene.layout.VBox;
import javafx.scene.shape.Rectangle;
import javafx.stage.Stage;

public class FxForm extends Application {
    @Override
    public void start(Stage stage) {
        MenuItem fresh = new MenuItem("_New");
        fresh.setAccelerator(KeyCombination.keyCombination("Shortcut+N"));
        MenuItem open = new MenuItem("_Open...");
        Menu recent = new Menu("_Recent");
        recent.getItems().addAll(new MenuItem("notes.txt"), new MenuItem("letter.txt"));
        CheckMenuItem wrap = new CheckMenuItem("_Word wrap");
        Menu file = new Menu("_File");
        file.getItems().addAll(fresh, open, recent, wrap);
        Menu edit = new Menu("_Edit");
        edit.getItems().addAll(new MenuItem("Cu_t"), new MenuItem("_Copy"));
        MenuBar bar = new MenuBar(file, edit);

        GridPane grid = new GridPane();
        grid.setHgap(8);
        grid.setVgap(8);
        grid.setPadding(new Insets(12));

        Label nameLabel = new Label("_Name:");
        nameLabel.setMnemonicParsing(true);
        TextField name = new TextField("Ada");
        nameLabel.setLabelFor(name);
        grid.addRow(0, nameLabel, name);

        // A label the program did not give to its field: named by where it stands.
        TextField city = new TextField();
        city.setPromptText("Where you live");
        grid.addRow(1, new Label("City:"), city);

        PasswordField password = new PasswordField();
        grid.addRow(2, new Label("Password:"), password);

        CheckBox news = new CheckBox("_Send me news");
        CheckBox terms = new CheckBox("Accept the terms");
        terms.setSelected(true);
        grid.add(news, 1, 3);
        grid.add(terms, 1, 4);

        ToggleGroup sizes = new ToggleGroup();
        RadioButton small = new RadioButton("Small");
        RadioButton medium = new RadioButton("Medium");
        RadioButton large = new RadioButton("Large");
        small.setToggleGroup(sizes);
        medium.setToggleGroup(sizes);
        large.setToggleGroup(sizes);
        medium.setSelected(true);
        TitledPane size = new TitledPane("Size", new HBox(8, small, medium, large));
        grid.add(size, 0, 5, 2, 1);

        ComboBox<String> colour = new ComboBox<>();
        colour.getItems().addAll("Red", "Green", "Blue");
        colour.getSelectionModel().select(0);
        grid.addRow(6, new Label("Colour:"), colour);

        Slider volume = new Slider(0, 100, 40);
        grid.addRow(7, new Label("Volume:"), volume);

        Spinner<Integer> copies = new Spinner<>(1, 10, 2);
        grid.addRow(8, new Label("Copies:"), copies);

        Button save = new Button("Sa_ve");
        save.setOnAction(e -> {
            Alert saved = new Alert(Alert.AlertType.INFORMATION, "Your changes were saved.");
            saved.setTitle("Saved");
            saved.setHeaderText(null);
            saved.initOwner(stage);
            saved.show();
        });
        Button refresh = new Button();
        refresh.setGraphic(new Rectangle(12, 12));
        refresh.setTooltip(new Tooltip("Refresh"));
        Hyperlink help = new Hyperlink("Help");
        grid.add(new HBox(8, save, refresh, help), 1, 9);

        stage.setTitle("FX Form");
        stage.setScene(new Scene(new VBox(bar, grid), 460, 520));
        stage.show();
        name.requestFocus();
    }

    public static void main(String[] args) {
        launch(args);
    }
}
