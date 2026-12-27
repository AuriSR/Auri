// The connection to Auri: a port on the loopback that Auri names with a
// secret only the user can read. Each end proves to the other that it knows
// the secret, which neither sends, before anything else is said
// (crates/auri/src/java.rs is the other end).
//
// Every message is a frame: a kind (one byte), the length of what follows
// (four bytes, least significant first), and that many bytes. From Auri: `R`
// a question (its number, what is asked, and of what). To Auri: `r` the
// answer (the number, how it went, the answer), `E` what happened in the
// program. Nothing that happens in the program ever waits for Auri: what is
// to be sent is queued, and what does not fit in the queue is dropped.
package auri.java;

import java.io.DataInputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.security.SecureRandom;
import java.util.concurrent.ArrayBlockingQueue;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;

public final class Link {
    public static final int VERSION = 1;
    private static final String GREETING = "auri-java 1 ";
    private static final int NONCE = 64;
    /** Longer frames end the connection: Auri asks nothing that long. */
    private static final int MOST_FRAME = 1 << 20;
    private static final int CONNECT_MS = 2000;
    private static final int GREETING_MS = 3000;
    private static final int MOST_GREETING = 4096;
    /** An answer longer than this is not sent: Auri ends a connection over a frame it finds too long. */
    private static final int MOST_ANSWER = 3 << 20;
    /** A question that waited this long is not asked of the program any more: Auri has given up on it. */
    private static final long STALE_NS = 2_000_000_000L;
    /** The bytes of what waits to be written, at most. */
    private static final long MOST_WAITING_BYTES = 8L << 20;
    /** Frames that wait to be written; what happens in the program beyond these is dropped. */
    private static final int MOST_WAITING = 2048;
    /** Questions that wait to be answered; beyond these Auri is told the program is busy. */
    private static final int MOST_ASKED = 256;

    public static final int OK = 0;
    public static final int GONE = 1;
    public static final int UNSUPPORTED = 2;
    public static final int BUSY = 3;
    public static final int FAILED = 4;

    /** Who answers Auri's questions. */
    public interface Answers {
        /** Writes the answer to `out`; throws {@link Gone}, {@link Unsupported}, or anything else. */
        void answer(int what, Wire.In in, Wire.Out out) throws Exception;

        /** Called about once a second while Auri asks nothing. */
        void idle();
    }

    public static final class Gone extends Exception {
        private static final long serialVersionUID = 1L;

        public Gone() {
            super(null, null, false, false);
        }
    }

    public static final class Unsupported extends Exception {
        private static final long serialVersionUID = 1L;

        public Unsupported() {
            super(null, null, false, false);
        }
    }

    /** The program did not get to the question in time. */
    public static final class Busy extends Exception {
        private static final long serialVersionUID = 1L;

        public Busy() {
            super(null, null, false, false);
        }
    }

    private static final class Asked {
        final int id;
        final int what;
        final byte[] body;
        final long at = System.nanoTime();

        Asked(int id, int what, byte[] body) {
            this.id = id;
            this.what = what;
            this.body = body;
        }
    }

    private final long greetingSince = System.nanoTime();
    private final java.util.concurrent.atomic.AtomicLong waitingBytes = new java.util.concurrent.atomic.AtomicLong();
    private final Socket socket;
    private final DataInputStream in;
    private final OutputStream out;
    private final BlockingQueue<byte[]> waiting = new ArrayBlockingQueue<byte[]>(MOST_WAITING);
    private final BlockingQueue<Asked> asked = new LinkedBlockingQueue<Asked>(MOST_ASKED);
    private volatile boolean closed;
    private volatile Answers answers;

    private Link(Socket socket) throws IOException {
        this.socket = socket;
        this.in = new DataInputStream(socket.getInputStream());
        this.out = socket.getOutputStream();
    }

    /** Connect and greet; null when Auri is not there or does not know the secret. */
    public static Link open(int port, String token, byte[] hello, int named) {
        Socket socket = new Socket();
        try {
            socket.setTcpNoDelay(true);
            socket.connect(new InetSocketAddress(InetAddress.getByAddress(new byte[] {127, 0, 0, 1}), port), CONNECT_MS);
            socket.setSoTimeout(GREETING_MS);
            Link link = new Link(socket);
            String ours = nonce();
            // A program Auri gave the agent to names itself: its secret is its own.
            link.write('H', (GREETING + ours + (named > 0 ? " " + named : "")).getBytes(StandardCharsets.US_ASCII));
            byte[] answer = link.read('O');
            if (answer.length != 2 * NONCE) {
                throw new IOException("a wrong greeting");
            }
            String theirs = new String(answer, 0, NONCE, StandardCharsets.US_ASCII);
            String proved = new String(answer, NONCE, NONCE, StandardCharsets.US_ASCII);
            if (!same(proved, proof("auri", token, ours))) {
                throw new IOException("the other end does not know the secret");
            }
            link.write('A', proof("agent", token, theirs).getBytes(StandardCharsets.US_ASCII));
            link.read('A');
            link.write('J', hello);
            socket.setSoTimeout(0);
            return link;
        } catch (Throwable e) {
            try {
                socket.close();
            } catch (IOException ignored) {
                // Closed as far as it can be.
            }
            return null;
        }
    }

    /** Serve until the connection ends: this thread reads, two more answer and write. */
    public void serve(Answers answers) {
        this.answers = answers;
        Thread writer = Agent.thread("Auri Java writer", new Runnable() {
            @Override
            public void run() {
                writing();
            }
        });
        Thread worker = Agent.thread("Auri Java answers", new Runnable() {
            @Override
            public void run() {
                answering();
            }
        });
        writer.start();
        worker.start();
        try {
            while (!closed) {
                int kind = in.readUnsignedByte();
                byte[] body = body();
                if (kind != 'R' || body.length < 5) {
                    continue;
                }
                int id = (body[0] & 0xff) | (body[1] & 0xff) << 8 | (body[2] & 0xff) << 16 | (body[3] & 0xff) << 24;
                if (!asked.offer(new Asked(id, body[4] & 0xff, body))) {
                    reply(id, BUSY, new byte[0]);
                }
            }
        } catch (Throwable ended) {
            // The connection ended, or Auri sent what cannot be read.
        } finally {
            close();
            writer.interrupt();
            worker.interrupt();
        }
    }

    private void answering() {
        while (!closed) {
            Asked a;
            try {
                a = asked.poll(1, TimeUnit.SECONDS);
            } catch (InterruptedException e) {
                return;
            }
            if (a == null) {
                try {
                    answers.idle();
                } catch (Throwable ignored) {
                    // Tried again next time.
                }
                continue;
            }
            try {
                if (System.nanoTime() - a.at > STALE_NS) {
                    reply(a.id, BUSY, new byte[0]);
                    continue;
                }
                Wire.Out body = new Wire.Out();
                int status = OK;
                try {
                    answers.answer(a.what, new Wire.In(a.body, 5), body);
                } catch (Gone e) {
                    status = GONE;
                } catch (Unsupported e) {
                    status = UNSUPPORTED;
                } catch (Busy e) {
                    status = BUSY;
                } catch (Wire.Malformed e) {
                    status = FAILED;
                } catch (InterruptedException e) {
                    return;
                } catch (Throwable e) {
                    status = FAILED;
                    body = new Wire.Out().text(e.getClass().getName());
                }
                byte[] answer = status == OK || status == FAILED ? body.bytes() : new byte[0];
                if (answer.length > MOST_ANSWER) {
                    status = FAILED;
                    answer = new byte[0];
                }
                reply(a.id, status, answer);
            } catch (Throwable broken) {
                // Nothing of the agent's reaches what the program does with a thread that failed.
                close();
                return;
            }
        }
    }

    private void reply(int id, int status, byte[] body) {
        byte[] frame = new byte[5 + 5 + body.length];
        head(frame, 'r', 5 + body.length);
        frame[5] = (byte) id;
        frame[6] = (byte) (id >>> 8);
        frame[7] = (byte) (id >>> 16);
        frame[8] = (byte) (id >>> 24);
        frame[9] = (byte) status;
        System.arraycopy(body, 0, frame, 10, body.length);
        // An answer is never dropped: the one that answers waits for room.
        try {
            while (!closed && !waiting.offer(frame, 200, TimeUnit.MILLISECONDS)) {
                // Auri reads slowly; what happened meanwhile makes room as it is written.
            }
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
    }

    /** Tell Auri what happened. Never waits: dropped when too much waits already. */
    public void tell(int kind, Wire.Out body) {
        if (closed) {
            return;
        }
        byte[] payload = body.bytes();
        byte[] frame = new byte[5 + 1 + payload.length];
        head(frame, 'E', 1 + payload.length);
        frame[5] = (byte) kind;
        System.arraycopy(payload, 0, frame, 6, payload.length);
        // Bounded by what it holds too, not by its count alone.
        if (waitingBytes.get() + frame.length > MOST_WAITING_BYTES) {
            return;
        }
        if (waiting.offer(frame)) {
            waitingBytes.addAndGet(frame.length);
        }
    }

    private void writing() {
        try {
            while (!closed) {
                byte[] frame = waiting.poll(1, TimeUnit.SECONDS);
                if (frame != null) {
                    if (frame[0] == 'E') {
                        waitingBytes.addAndGet(-frame.length);
                    }
                    out.write(frame);
                    out.flush();
                }
            }
        } catch (Throwable ended) {
            close();
        }
    }

    public boolean closed() {
        return closed;
    }

    public void close() {
        closed = true;
        try {
            socket.close();
        } catch (IOException ignored) {
            // Closed as far as it can be.
        }
    }

    private static void head(byte[] frame, int kind, int length) {
        frame[0] = (byte) kind;
        frame[1] = (byte) length;
        frame[2] = (byte) (length >>> 8);
        frame[3] = (byte) (length >>> 16);
        frame[4] = (byte) (length >>> 24);
    }

    private void write(int kind, byte[] body) throws IOException {
        byte[] frame = new byte[5 + body.length];
        head(frame, kind, body.length);
        System.arraycopy(body, 0, frame, 5, body.length);
        out.write(frame);
        out.flush();
    }

    private byte[] body() throws IOException {
        return body(MOST_FRAME);
    }

    private byte[] body(int most) throws IOException {
        int length = (in.readUnsignedByte()) | in.readUnsignedByte() << 8 | in.readUnsignedByte() << 16 | in.readUnsignedByte() << 24;
        if (length < 0 || length > most) {
            throw new IOException("a frame too long");
        }
        byte[] body = new byte[length];
        in.readFully(body);
        return body;
    }

    private byte[] read(int kind) throws IOException {
        // Before the other end has proved itself: short frames only, and all of them within the time.
        if (System.nanoTime() - greetingSince > GREETING_MS * 1_000_000L) {
            throw new IOException("no greeting");
        }
        int got = in.readUnsignedByte();
        byte[] body = body(MOST_GREETING);
        if (got != kind) {
            throw new IOException("a wrong greeting");
        }
        return body;
    }

    private static String nonce() {
        byte[] bytes = new byte[NONCE / 2];
        new SecureRandom().nextBytes(bytes);
        return hex(bytes);
    }

    /** What proves that `who` knows the secret, for the other end's nonce. */
    private static String proof(String who, String token, String nonce) throws Exception {
        MessageDigest sha = MessageDigest.getInstance("SHA-256");
        sha.update(who.getBytes(StandardCharsets.US_ASCII));
        sha.update(token.getBytes(StandardCharsets.US_ASCII));
        sha.update(nonce.getBytes(StandardCharsets.US_ASCII));
        return hex(sha.digest());
    }

    /** Equal, in a time that does not tell how much of it was. */
    private static boolean same(String a, String b) {
        if (a.length() != b.length()) {
            return false;
        }
        int differ = 0;
        for (int i = 0; i < a.length(); i++) {
            differ |= a.charAt(i) ^ b.charAt(i);
        }
        return differ == 0;
    }

    private static String hex(byte[] bytes) {
        StringBuilder s = new StringBuilder(bytes.length * 2);
        for (byte b : bytes) {
            s.append(Character.forDigit((b >> 4) & 0xf, 16)).append(Character.forDigit(b & 0xf, 16));
        }
        return s.toString();
    }
}
