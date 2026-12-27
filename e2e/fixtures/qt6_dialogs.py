#!/usr/bin/env python3
"""Qt 6 fixture: a button that asks a question in a message box, and a
table with column headers."""
import sys
from PySide6.QtWidgets import QApplication, QWidget, QVBoxLayout, QPushButton, QMessageBox, QTreeWidget, QTreeWidgetItem

app = QApplication(sys.argv)
win = QWidget()
win.setWindowTitle("Auri Qt6 Dialogs")
layout = QVBoxLayout(win)

def ask():
    box = QMessageBox(win)
    box.setWindowTitle("Confirm")
    box.setText("Delete the file?")
    box.setInformativeText("This cannot be undone.")
    box.addButton("Cancel", QMessageBox.ButtonRole.RejectRole)
    box.addButton("Delete", QMessageBox.ButtonRole.AcceptRole)
    box.exec()

button = QPushButton("Delete")
button.clicked.connect(ask)
layout.addWidget(button)

table = QTreeWidget()
table.setAccessibleName("Files")
table.setHeaderLabels(["Name", "Size", "Changed"])
table.setRootIsDecorated(False)
for row in (("report.odt", "12 KB", "Monday"), ("notes.txt", "1 KB", "Tuesday"), ("main.rs", "8 KB", "Friday")):
    QTreeWidgetItem(table, list(row))
layout.addWidget(table)

win.show()
button.setFocus()
sys.exit(app.exec())
