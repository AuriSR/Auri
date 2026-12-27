#!/usr/bin/env python3
"""Qt 6 fixture: things that happen away from the focus — a status bar text, a message, a progress bar, an announcement. Test fixture only."""
import sys
from PySide6.QtCore import QTimer
from PySide6.QtGui import QAccessible
from PySide6.QtWidgets import QApplication, QMainWindow, QWidget, QVBoxLayout, QHBoxLayout, QLabel, QPushButton, QProgressBar

app = QApplication(sys.argv)
win = QMainWindow(); win.setWindowTitle("Auri Qt6 Notices"); win.resize(600, 400)
central = QWidget(); win.setCentralWidget(central); v = QVBoxLayout(central)
warning = QLabel("Disk almost full"); warning.setAccessibleName("Disk almost full"); warning.hide(); v.addWidget(warning)
h = QHBoxLayout(); v.addLayout(h)
save = QPushButton("Save"); warn = QPushButton("Warn"); work = QPushButton("Work"); tell = QPushButton("Announce")
for b in (save, warn, work, tell):
    h.addWidget(b)
progress = QProgressBar(); progress.setAccessibleName("Copying"); progress.setRange(0, 100); v.addWidget(progress)
count = [0]
timer = QTimer(); timer.setInterval(200)


def on_save():
    count[0] += 1
    win.statusBar().showMessage("Saved %d files" % count[0])


def step():
    progress.setValue(min(100, progress.value() + 10))
    if progress.value() >= 100:
        timer.stop()


def on_work():
    progress.setValue(0); timer.start()


def on_tell():
    try:
        from PySide6.QtGui import QAccessibleAnnouncementEvent
        QAccessible.updateAccessibility(QAccessibleAnnouncementEvent(tell, "Three new messages"))
    except ImportError:
        pass


timer.timeout.connect(step)
save.clicked.connect(on_save); warn.clicked.connect(warning.show); work.clicked.connect(on_work); tell.clicked.connect(on_tell)
win.statusBar().showMessage("")
win.show(); save.setFocus()
sys.exit(app.exec())
