#!/usr/bin/env python3
"""Qt 6 fixture: controls whose state, value, or selection changes while they have focus. Test fixture only."""
import sys
from PySide6.QtCore import Qt
from PySide6.QtGui import QAction
from PySide6.QtWidgets import (QApplication, QMainWindow, QWidget, QVBoxLayout, QHBoxLayout, QLabel, QCheckBox,
                               QPushButton, QGroupBox, QRadioButton, QSlider, QSpinBox, QComboBox, QTabWidget,
                               QTreeWidget, QTreeWidgetItem)

app = QApplication(sys.argv)
win = QMainWindow(); win.setWindowTitle("Auri Qt6 Widgets"); win.resize(700, 700)

file_menu = win.menuBar().addMenu("&File")
file_menu.addAction("New"); file_menu.addAction("Open…")
wrap = QAction("Word wrap", win); wrap.setCheckable(True); file_menu.addAction(wrap)
recent = file_menu.addMenu("Recent"); recent.addAction("one.txt"); recent.addAction("two.txt")
disabled = file_menu.addAction("Print"); disabled.setEnabled(False)
file_menu.addAction("Quit").triggered.connect(app.quit)
edit_menu = win.menuBar().addMenu("&Edit"); edit_menu.addAction("Copy"); edit_menu.addAction("Paste")

central = QWidget(); win.setCentralWidget(central); v = QVBoxLayout(central)


def labelled(text, widget):
    h = QHBoxLayout(); label = QLabel(text); label.setBuddy(widget)
    h.addWidget(label); h.addWidget(widget); v.addLayout(h)


check = QCheckBox("Play sound"); v.addWidget(check)
bold = QPushButton("Bold"); bold.setCheckable(True); v.addWidget(bold)
billing = QGroupBox("Billing"); bh = QHBoxLayout(billing)
monthly = QRadioButton("Monthly"); yearly = QRadioButton("Yearly"); monthly.setChecked(True)
bh.addWidget(monthly); bh.addWidget(yearly); v.addWidget(billing)
volume = QSlider(Qt.Horizontal); volume.setRange(0, 100); volume.setSingleStep(10); volume.setValue(40)
labelled("&Volume", volume)
copies = QSpinBox(); copies.setRange(1, 10); copies.setValue(2)
labelled("&Copies", copies)
language = QComboBox(); language.addItems(["English", "Turkish", "German"])
labelled("&Language", language)
advanced = QGroupBox("Advanced"); advanced.setCheckable(True); advanced.setChecked(False)
av = QVBoxLayout(advanced); av.addWidget(QCheckBox("Verbose")); v.addWidget(advanced)
tabs = QTabWidget()
for title in ("General", "Privacy", "About"):
    tabs.addTab(QLabel(title + " page"), title)
v.addWidget(tabs)
tree = QTreeWidget(); tree.setAccessibleName("Files"); tree.setHeaderLabels(["Name", "Size"])
QTreeWidgetItem(tree, ["report.odt", "12 KB"]); QTreeWidgetItem(tree, ["notes.txt", "1 KB"])
src = QTreeWidgetItem(tree, ["src", "folder"]); QTreeWidgetItem(src, ["main.rs", "4 KB"])
v.addWidget(tree)
bh = QHBoxLayout(); apply_button = QPushButton("Apply"); reset = QPushButton("Reset")
bh.addWidget(apply_button); bh.addWidget(reset); v.addLayout(bh)


def applied():
    apply_button.setText("Applied")
    reset.setEnabled(False)


apply_button.clicked.connect(applied)
win.show(); check.setFocus()
sys.exit(app.exec())
