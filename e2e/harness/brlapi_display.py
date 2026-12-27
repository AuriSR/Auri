#!/usr/bin/env python3
"""A braille display for the end-to-end tests: BRLTTY's BrlAPI server, as
far as Auri uses it, on a TCP port of 127.0.0.1 with no authentication.

It writes the host Auri is to use (BRLAPI_HOST) to HOST_FILE, records the
cells of every write to RECORD (one line of Unicode braille each), and
presses the keys written as lines to the FIFO KEYS: fwinlt, fwinrt, lnup,
lndn, "route N", "dots N" (the dots typed on the braille keyboard, dot 1
the lowest bit, none the space bar), backspace, enter.

usage: brlapi_display.py HOST_FILE RECORD KEYS [COLUMNS]
"""
import os
import socket
import struct
import sys
import threading

PORT_BASE = 4101
VERSION = 8
CMD = 0x20000000
KEYS = {"lnup": CMD | 0x01, "lndn": CMD | 0x02, "fwinlt": CMD | 0x17, "fwinrt": CMD | 0x18}
ROUTE = CMD | (1 << 16)
# The dots typed on the braille keyboard (BRLTTY's PASSDOTS), and the
# Backspace and Enter it makes of dot 7 and dot 8 (key symbols).
DOTS = CMD | (0x22 << 16)
KEYS.update({"backspace": 0xFF08, "enter": 0xFF0D})
# The answers and the keys go out on one connection from two threads.
LOCK = threading.Lock()


def kind(c):
    return ord(c)


def send(conn, t, body=b""):
    with LOCK:
        conn.sendall(struct.pack(">II", len(body), kind(t)) + body)


def receive(conn):
    head = exact(conn, 8)
    size, t = struct.unpack(">II", head)
    return chr(t), exact(conn, size)


def exact(conn, n):
    data = b""
    while len(data) < n:
        part = conn.recv(n - len(data))
        if not part:
            raise EOFError
        data += part
    return data


def cells(body):
    """The dots of a write: region, text, the dots taken away, those put on."""
    flags, = struct.unpack_from(">I", body, 0)
    at = 4
    size = 0
    if flags & 0x02:
        _, size = struct.unpack_from(">II", body, at)
        at += 8
    if flags & 0x04:
        length, = struct.unpack_from(">I", body, at)
        at += 4 + length
    if flags & 0x08:
        at += size
    dots = body[at:at + size] if flags & 0x10 else bytes(size)
    return "".join(chr(0x2800 + d) for d in dots).rstrip("⠀")


def serve(conn, columns, record, current):
    send(conn, "v", struct.pack(">I", VERSION))
    assert receive(conn) == ("v", struct.pack(">I", VERSION))
    send(conn, "a", struct.pack(">I", kind("N")))
    while True:
        t, body = receive(conn)
        if t == "s":
            send(conn, "s", struct.pack(">II", columns, 1))
        elif t == "n":
            send(conn, "n", b"stand-in\0")
        elif t in "tmu":
            if t == "t":
                current[0] = conn
            send(conn, "A")
        elif t == "w":
            with open(record, "a", encoding="utf-8") as f:
                f.write(cells(body) + "\n")
            send(conn, "A")
        elif t == "L":
            current[0] = None
            send(conn, "A")
            return


def press(keys, current):
    while True:
        with open(keys, encoding="utf-8") as f:
            for line in f:
                words = line.split()
                if not words:
                    continue
                if words[0] == "route":
                    code = ROUTE | int(words[1])
                elif words[0] == "dots":
                    code = DOTS | int(words[1])
                else:
                    code = KEYS[words[0]]
                conn = current[0]
                if conn is not None:
                    send(conn, "k", struct.pack(">Q", code))


def main():
    host_file, record, keys = sys.argv[1:4]
    columns = int(sys.argv[4]) if len(sys.argv) > 4 else 40
    open(record, "w").close()
    if not os.path.exists(keys):
        os.mkfifo(keys)
    server = socket.socket()
    server.bind(("127.0.0.1", 0))
    server.listen()
    port = server.getsockname()[1]
    with open(host_file + ".tmp", "w") as f:
        f.write("127.0.0.1:%d\n" % (port - PORT_BASE))
    os.rename(host_file + ".tmp", host_file)
    current = [None]
    threading.Thread(target=press, args=(keys, current), daemon=True).start()
    while True:
        conn, _ = server.accept()
        try:
            serve(conn, columns, record, current)
        except (EOFError, ConnectionError):
            pass
        current[0] = None
        conn.close()


if __name__ == "__main__":
    main()
