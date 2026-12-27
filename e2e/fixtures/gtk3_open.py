"""GTK 3's dialog for opening a file, on folders of its own: a big one, whose rows come only once
the folder has been read, and a small one. The files are of one day long ago, so that the dialog
says the same of them on every day."""
import os
import tempfile
import time

import gi

gi.require_version("Gtk", "3.0")
from gi.repository import Gtk  # noqa: E402

LONG_AGO = 1_000_000_000  # 9 September 2001, 01:46 in this time zone
os.environ["TZ"] = "UTC"
time.tzset()
# In the runtime directory of the isolated session, which goes with it.
top = tempfile.mkdtemp(prefix="open-", dir=os.environ.get("XDG_RUNTIME_DIR"))
for folder, files in (("big", 3000), ("small", 3)):
    os.mkdir(os.path.join(top, folder))
    for n in range(1, files + 1):
        path = os.path.join(top, folder, f"file {n:04}.txt")
        with open(path, "w", encoding="utf-8") as f:
            f.write("x")
        os.utime(path, (LONG_AGO, LONG_AGO))
    os.utime(os.path.join(top, folder), (LONG_AGO, LONG_AGO))

dialog = Gtk.FileChooserDialog(title="Open", action=Gtk.FileChooserAction.OPEN)
dialog.add_buttons("Cancel", Gtk.ResponseType.CANCEL, "Open", Gtk.ResponseType.ACCEPT)
dialog.set_current_folder(top)
dialog.set_default_size(900, 600)
dialog.run()
