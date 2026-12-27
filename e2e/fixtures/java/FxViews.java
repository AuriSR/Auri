// A JavaFX window with a list, a tree, a table and a text, each on a tab,
// for the scenarios that read JavaFX programs through Auri's agent.

import javafx.application.Application;
import javafx.beans.property.SimpleBooleanProperty;
import javafx.beans.property.SimpleIntegerProperty;
import javafx.beans.property.SimpleStringProperty;
import javafx.geometry.Insets;
import javafx.scene.Scene;
import javafx.scene.control.Button;
import javafx.scene.control.Label;
import javafx.scene.control.ListView;
import javafx.scene.control.ProgressBar;
import javafx.scene.control.Tab;
import javafx.scene.control.TabPane;
import javafx.scene.control.TableColumn;
import javafx.scene.control.TableView;
import javafx.scene.control.TextArea;
import javafx.scene.control.TreeItem;
import javafx.scene.control.TreeView;
import javafx.scene.control.cell.CheckBoxTableCell;
import javafx.scene.layout.VBox;
import javafx.stage.Stage;

public class FxViews extends Application {
    public static final class Person {
        final SimpleStringProperty name;
        final SimpleIntegerProperty age;
        final SimpleBooleanProperty member;

        Person(String name, int age, boolean member) {
            this.name = new SimpleStringProperty(name);
            this.age = new SimpleIntegerProperty(age);
            this.member = new SimpleBooleanProperty(member);
        }
    }

    private static VBox with(String label, javafx.scene.control.Control control) {
        Label named = new Label(label);
        named.setLabelFor(control);
        VBox box = new VBox(6, named, control);
        box.setPadding(new Insets(10));
        return box;
    }

    @Override
    public void start(Stage stage) {
        ListView<String> fruit = new ListView<>();
        fruit.getItems().addAll("Apple", "Banana", "Cherry", "Damson");

        TreeItem<String> root = new TreeItem<>("Projects");
        TreeItem<String> auri = new TreeItem<>("Auri");
        auri.getChildren().add(new TreeItem<>("src"));
        auri.getChildren().add(new TreeItem<>("docs"));
        TreeItem<String> notes = new TreeItem<>("Notes");
        root.getChildren().add(auri);
        root.getChildren().add(notes);
        root.setExpanded(true);
        TreeView<String> tree = new TreeView<>(root);

        TableView<Person> people = new TableView<>();
        people.setEditable(true);
        TableColumn<Person, String> nameColumn = new TableColumn<>("Name");
        nameColumn.setCellValueFactory(row -> row.getValue().name);
        TableColumn<Person, Number> ageColumn = new TableColumn<>("Age");
        ageColumn.setCellValueFactory(row -> row.getValue().age);
        TableColumn<Person, Boolean> memberColumn = new TableColumn<>("Member");
        memberColumn.setCellValueFactory(row -> row.getValue().member);
        memberColumn.setCellFactory(CheckBoxTableCell.forTableColumn(memberColumn));
        people.getColumns().add(nameColumn);
        people.getColumns().add(ageColumn);
        people.getColumns().add(memberColumn);
        people.getItems().addAll(new Person("Ada", 36, true), new Person("Grace", 45, false), new Person("Linus", 28, true));
        people.getSelectionModel().setCellSelectionEnabled(true);

        TextArea text = new TextArea("First line\nSecond line has more words\n\nLast line");
        ProgressBar progress = new ProgressBar(0.4);
        VBox textBox = with("Notes", text);
        textBox.getChildren().add(progress);

        TabPane tabs = new TabPane(new Tab("List", with("Fruit", fruit)), new Tab("Tree", with("Folders", tree)), new Tab("Table", with("People", people)),
                new Tab("Text", textBox));
        tabs.setTabClosingPolicy(TabPane.TabClosingPolicy.UNAVAILABLE);

        stage.setTitle("FX Views");
        // JavaFX never moves the keyboard to the root of a scene with the Tab key: the tabs are inside one.
        stage.setScene(new Scene(new VBox(tabs, new Button("Close")), 520, 460));
        stage.show();
        tabs.requestFocus();
    }

    public static void main(String[] args) {
        launch(args);
    }
}
