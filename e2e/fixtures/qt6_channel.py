#!/usr/bin/env python3
"""A stand-in for Konversation's window, built as Konversation builds it: the messages of a channel a page of text that
is only read, a field to write below it, and another channel behind the one shown. Old lines go at the top. Every
F-key plays one thing that happens in the channels. Test fixture only."""
import sys

from PySide6.QtCore import Qt, QTimer
from PySide6.QtGui import QKeySequence, QShortcut, QTextCharFormat, QTextCursor
from PySide6.QtWidgets import QApplication, QLineEdit, QStackedWidget, QTextBrowser, QVBoxLayout, QWidget

app = QApplication(sys.argv)
app.setApplicationName("konversation")
window = QWidget()
window.setWindowTitle("Konversation")
box = QVBoxLayout(window)
channels = QStackedWidget()
box.addWidget(channels)


def channel():
    text = QTextBrowser()
    text.document().setMaximumBlockCount(4)
    channels.addWidget(text)
    return text


rust, other = channel(), channel()
entry = QLineEdit()
entry.setAccessibleName("Message")
box.addWidget(entry)
QWidget.setTabOrder(rust, entry)


def last_line_formatted_anew():
    cursor = rust.textCursor()
    cursor.movePosition(QTextCursor.MoveOperation.End)
    cursor.movePosition(QTextCursor.MoveOperation.StartOfBlock, QTextCursor.MoveMode.KeepAnchor)
    text = cursor.selectedText()
    bold = QTextCharFormat()
    bold.setFontWeight(700)
    cursor.insertText(text, bold)


def cleared():
    rust.clear()
    rust.append("[10:07] <Ada> After the clearing")


PLAYS = {
    Qt.Key.Key_F2: lambda: rust.append("[10:01] <Ada> Hello there"),
    Qt.Key.Key_F3: lambda: other.append("[10:02] <Bob> In the other channel"),
    Qt.Key.Key_F4: last_line_formatted_anew,
    Qt.Key.Key_F5: lambda: [rust.append(f"[10:0{n}] <Eve> Message {n}") for n in (3, 4, 5, 6)],
    Qt.Key.Key_F6: cleared,
}
for key, play in PLAYS.items():
    QShortcut(QKeySequence(key), window, activated=lambda play=play: QTimer.singleShot(200, play))
window.resize(500, 400)
window.show()
entry.setFocus()
sys.exit(app.exec())
