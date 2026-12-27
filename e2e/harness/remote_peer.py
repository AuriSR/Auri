#!/usr/bin/env python3
"""A Remote Access server with a controlling NVDA already in its channel, for Auri to join.

Speaks NVDA's protocol (version 2) as its relay server and its leader do: TLS, one JSON object per
line. Auri connects with a link that skips checking the certificate, made here for the run. When
Auri has joined, the "leader" sends the keys given (Windows virtual-key codes, as NVDA sends them),
one every KEY_DELAY seconds, and writes every message Auri sends to the log, a line each:
"speak <text>", "cancel", "tone <hz> <ms>", "wave <file>", or the kind of message.

usage: remote_peer.py PORT KEY LOG [vk[+]...]   e.g. 9 (Tab), 45+84 (Insert+T: press both, release both)

With PEER_BRAILLE=<cells> the leader has a braille display of so many cells: it tells Auri so on
joining, the cells Auri sends are logged as Unicode braille, a line each, to a log of their own
(LOG with "_cells" for "_peer": they come apart from the speech), and an argument "br:<script>"
presses a key of that display that runs NVDA's script (braille_scrollForward).

With ROLE=slave the computer in the channel is a controlled NVDA instead: once Auri has joined, it
says each argument after LOG as NVDA sends speech (a "speak" with a "cancel" before it), and the
keys Auri sends are written to the log ("key <vk> down|up").
"""
import json, os, socket, ssl, subprocess, sys, tempfile, threading, time

port, key, log_path = int(sys.argv[1]), sys.argv[2], sys.argv[3]
keys = sys.argv[4:]
role = os.environ.get("ROLE", "master")
braille = int(os.environ.get("PEER_BRAILLE", "0"))
cells_log = open(log_path.replace("_peer.", "_cells."), "w", buffering=1) if braille else None
delay = float(os.environ.get("KEY_DELAY", "0.8"))
log = open(log_path, "w", buffering=1)

# A certificate of its own, as NVDA's server makes one.
work = tempfile.mkdtemp()
cert, private = os.path.join(work, "cert.pem"), os.path.join(work, "key.pem")
subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-keyout", private, "-out", cert,
                "-days", "2", "-subj", "/CN=localhost"], check=True, capture_output=True)
context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
context.load_cert_chain(cert, private)
listener = socket.create_server(("127.0.0.1", port))
print("listening", flush=True)

def send(conn, **message):
    conn.sendall(json.dumps(message).encode() + b"\n")

# Scan codes NVDA sends with the keys used here (set 1), and whether each is extended.
SCAN = {9: (0x0F, False), 13: (0x1C, False), 45: (0x52, True), 84: (0x14, False), 38: (0x48, True), 40: (0x50, True), 0xA2: (0x1D, False)}

def press(conn, combo):
    if combo.startswith("br:"):
        script = combo[3:]
        send(conn, type="braille_input", source="brltty", id=script, dots=0, space=False,
             scriptPath=["globalCommands", "GlobalCommands", script], origin=2)
        return
    codes = [int(c) for c in combo.split("+")]
    for pressed in (True, False):
        for vk in (codes if pressed else reversed(codes)):
            scan, extended = SCAN.get(vk, (0, False))
            send(conn, type="key", vk_code=vk, extended=extended, pressed=pressed, scan_code=scan, origin=2)
            time.sleep(0.05)

def describe(message):
    kind = message.get("type")
    if kind == "speak":
        words = " ".join(item for item in message.get("sequence", []) if isinstance(item, str))
        return f"speak {words}"
    if kind == "tone":
        return f"tone {int(message.get('hz', 0))} {message.get('length')}"
    if kind == "wave":
        return f"wave {message.get('fileName')}"
    if kind == "key":
        return f"key {message.get('vk_code')} {'down' if message.get('pressed') else 'up'}"
    return kind

def serve(conn):
    buffer, joined = b"", False
    while True:
        data = conn.recv(65536)
        if not data:
            log.write("closed\n")
            return
        buffer += data
        while b"\n" in buffer:
            line, _, buffer = buffer.partition(b"\n")
            message = json.loads(line)
            if not joined:
                if message.get("type") == "join":
                    if message.get("channel") != key:
                        send(conn, type="error", message="incorrect_password")
                        log.write("wrong key\n")
                        return
                    log.write(f"joined as {message.get('connection_type')}\n")
                    send(conn, type="channel_joined", channel=key, user_ids=[2], clients=[{"id": 2, "connection_type": role}])
                    joined = True
                    if braille and role == "master":
                        send(conn, type="set_braille_info", name="brltty", numCells=braille, origin=2)
                    threading.Thread(target=lead, args=(conn,), daemon=True).start()
                continue
            if message.get("type") == "display" and cells_log:
                cells_log.write("".join(chr(0x2800 + c) for c in message.get("cells", [])).rstrip("\u2800") + "\n")
                continue
            log.write(describe(message) + "\n")

def lead(conn):
    time.sleep(1.0)
    for item in keys:
        if role == "slave":
            send(conn, type="cancel", origin=2)
            send(conn, type="speak", sequence=[item], priority=0, origin=2)
        else:
            press(conn, item)
        time.sleep(delay)
    log.write("all sent\n")

# Connections whose handshake fails (a client that asks for the certificate and gives up on it)
# are passed by, as a server does; the first one that gets through is served.
while True:
    raw, _ = listener.accept()
    try:
        conn = context.wrap_socket(raw, server_side=True)
    except (OSError, ssl.SSLError):
        continue
    with conn:
        try:
            serve(conn)
        except (OSError, ValueError) as e:
            log.write(f"ended: {e}\n")
    break
