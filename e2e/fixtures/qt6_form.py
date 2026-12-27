#!/usr/bin/env python3
"""Qt 6 fixture: a small form with known names, roles and text. Test fixture only."""
import sys
from PySide6.QtWidgets import (QApplication, QWidget, QVBoxLayout, QHBoxLayout, QLabel,
                               QLineEdit, QGroupBox, QCheckBox, QPlainTextEdit, QPushButton)
app = QApplication(sys.argv)
w = QWidget(); w.setWindowTitle("Auri Qt6 Fixture"); w.resize(600, 400)
v = QVBoxLayout(w)
v.addWidget(QLabel("This text cannot take focus.\nSecond line of static text."))
h = QHBoxLayout(); lbl = QLabel("&Name:"); e = QLineEdit("Ada Lovelace"); lbl.setBuddy(e)
h.addWidget(lbl); h.addWidget(e); v.addLayout(h)
pw = QLineEdit("hunter2-secret"); pw.setEchoMode(QLineEdit.Password); pw.setAccessibleName("Password"); v.addWidget(pw)
g = QGroupBox("Notifications"); gv = QVBoxLayout(g)
c1 = QCheckBox("Play sound"); c1.setChecked(True); c2 = QCheckBox("Show banner")
gv.addWidget(c1); gv.addWidget(c2); v.addWidget(g)
t = QPlainTextEdit("First line of notes.\nSecond line has more words in it.\nThird line."); t.setAccessibleName("Notes"); v.addWidget(t)
bh = QHBoxLayout(); save = QPushButton("Save"); cancel = QPushButton("Cancel"); unl = QPushButton("")
for b in (save, cancel, unl): bh.addWidget(b)
v.addLayout(bh)
status = QLabel("Ready"); v.addWidget(status)
save.clicked.connect(lambda: status.setText("Saved"))
w.show(); e.setFocus()
sys.exit(app.exec())
