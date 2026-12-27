#!/usr/bin/env python3
"""A help file (CHM) for Wine's help viewer (hh.exe), written without a help
compiler: its topics are stored as they are, uncompressed, which a CHM may do
and Wine's reader of them takes. Its pages are shown by MSHTML, as in
Internet Explorer.

usage: wine_help.py <out.chm>
"""
import struct
import sys
import uuid

TITLE = "Fruit Shop Help"
TOPICS = {
    "/start.htm": """<html><head><meta charset="utf-8"><title>Welcome</title></head><body>
<h1>Welcome</h1>
<p>Fruit Shop sells fresh fruit.</p>
<h2>Paying</h2>
<p>Pay by card or in cash. <a href="returns.htm">Returns</a> are free.</p>
</body></html>
""",
    "/returns.htm": """<html><head><meta charset="utf-8"><title>Returns</title></head><body>
<h1>Returns</h1>
<p>Bring fruit back within 2 days. <a href="start.htm">Welcome</a></p>
</body></html>
""",
    "/contents.hhc": """<html><body>
<object type="text/site properties"></object>
<ul>
<li><object type="text/sitemap"><param name="Name" value="Welcome"><param name="Local" value="start.htm"></object>
<li><object type="text/sitemap"><param name="Name" value="Returns"><param name="Local" value="returns.htm"></object>
</ul>
</body></html>
""",
}
START = "start.htm"
CHUNK = 0x1000


def encint(n):
    """The CHM's variable length number: 7 bits a byte, the first byte the highest, all but the last marked."""
    out = [n & 0x7F]
    n >>= 7
    while n:
        out.append(0x80 | (n & 0x7F))
        n >>= 7
    return bytes(reversed(out))


def system_file():
    """#SYSTEM: what the viewer reads first (version 3, then code, length and data of each entry)."""
    entries = [(0, "contents.hhc"), (2, START), (3, TITLE), (6, "help")]
    body = struct.pack("<I", 3)
    for code, text in entries:
        data = text.encode("cp1252") + b"\0"
        body += struct.pack("<HH", code, len(data)) + data
    body += struct.pack("<HHI", 4, 4, 0x409)
    return body


def build():
    files = dict(TOPICS)
    files["/#SYSTEM"] = system_file()
    content, entries = b"", []
    for name in sorted(files, key=str.lower):
        data = files[name] if isinstance(files[name], bytes) else files[name].encode("utf-8")
        entries.append((name, len(content), len(data)))
        content += data
    # The one listing chunk (PMGL): its entries, then free space to the end of the chunk.
    listed = b"".join(encint(len(n.encode())) + n.encode() + encint(0) + encint(at) + encint(size) for n, at, size in entries)
    free = CHUNK - 20 - len(listed)
    assert free >= 2, "too many topics for one listing chunk"
    chunk = b"PMGL" + struct.pack("<IIii", free, 0, -1, -1) + listed
    chunk += b"\0" * (CHUNK - len(chunk) - 2) + struct.pack("<H", len(entries))
    # The directory's header (ITSP): one listing chunk, no index chunks.
    itsp = b"ITSP" + struct.pack("<IIIIIIiiiiII", 1, 0x54, 0x0A, CHUNK, 2, 1, -1, 0, 0, -1, 1, 0x409)
    itsp += uuid.UUID("5D02926A-212E-11D0-9DF9-00A0C922E6EC").bytes_le + struct.pack("<Iiii", 0x54, -1, -1, -1)
    directory = itsp + chunk
    head_len, section0_len = 0x60, 0x18
    section0_at = head_len
    directory_at = section0_at + section0_len
    content_at = directory_at + len(directory)
    size = content_at + len(content)
    itsf = b"ITSF" + struct.pack("<IIII", 3, head_len, 1, 0) + struct.pack("<I", 0x409)
    itsf += uuid.UUID("7C01FD10-7BAA-11D0-9E0C-00A0C922E6EC").bytes_le + uuid.UUID("7C01FD11-7BAA-11D0-9E0C-00A0C922E6EC").bytes_le
    itsf += struct.pack("<QQQQQ", section0_at, section0_len, directory_at, len(directory), content_at)
    section0 = struct.pack("<IIQII", 0x1FE, 0, size, 0, 0)
    assert len(itsf) == head_len and len(itsp) == 0x54 and len(section0) == section0_len
    return itsf + section0 + directory + content


if __name__ == "__main__":
    with open(sys.argv[1], "wb") as out:
        out.write(build())
