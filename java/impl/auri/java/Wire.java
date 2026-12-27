// What is written to Auri and read from it: numbers least significant byte
// first, texts as their length in bytes and UTF-8 (crates/auri/src/java_wire.rs
// reads and writes the same).
package auri.java;

import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;

public final class Wire {
    /** The longest text put into one answer, in characters: what is longer is cut. */
    public static final int MOST_TEXT = 200_000;

    private Wire() {
    }

    public static final class Out {
        private final ByteArrayOutputStream bytes = new ByteArrayOutputStream(256);

        public Out u8(int v) {
            bytes.write(v & 0xff);
            return this;
        }

        public Out bool(boolean v) {
            return u8(v ? 1 : 0);
        }

        public Out u16(int v) {
            bytes.write(v & 0xff);
            bytes.write((v >>> 8) & 0xff);
            return this;
        }

        public Out i32(int v) {
            bytes.write(v & 0xff);
            bytes.write((v >>> 8) & 0xff);
            bytes.write((v >>> 16) & 0xff);
            bytes.write((v >>> 24) & 0xff);
            return this;
        }

        public Out i64(long v) {
            i32((int) v);
            return i32((int) (v >>> 32));
        }

        public Out f64(double v) {
            return i64(Double.doubleToRawLongBits(v));
        }

        public Out text(String v) {
            if (v == null) {
                v = "";
            }
            if (v.length() > MOST_TEXT) {
                int end = MOST_TEXT;
                // Never half of a character written in two.
                if (Character.isHighSurrogate(v.charAt(end - 1))) {
                    end--;
                }
                v = v.substring(0, end);
            }
            byte[] utf8 = v.getBytes(StandardCharsets.UTF_8);
            i32(utf8.length);
            bytes.write(utf8, 0, utf8.length);
            return this;
        }

        /** An object: the component's number, then its place below it. */
        public Out object(Ref ref) {
            if (ref == null) {
                i32(-1);
                return u8(0);
            }
            i32(ref.id);
            u8(ref.path.length);
            for (int index : ref.path) {
                i32(index);
            }
            return this;
        }

        public Out rect(java.awt.Rectangle r) {
            if (r == null) {
                return i32(0).i32(0).i32(0).i32(0);
            }
            return i32(r.x).i32(r.y).i32(r.width).i32(r.height);
        }

        /** What another has written, after what is written here. */
        public Out all(Out other) {
            byte[] more = other.bytes.toByteArray();
            bytes.write(more, 0, more.length);
            return this;
        }

        public int size() {
            return bytes.size();
        }

        public byte[] bytes() {
            return bytes.toByteArray();
        }
    }

    /** What was read wrongly laid out. */
    public static final class Malformed extends Exception {
        private static final long serialVersionUID = 1L;
    }

    public static final class In {
        private final byte[] bytes;
        private int at;

        public In(byte[] bytes, int from) {
            this.bytes = bytes;
            this.at = from;
        }

        private void need(int n) throws Malformed {
            if (n < 0 || bytes.length - at < n) {
                throw new Malformed();
            }
        }

        public int u8() throws Malformed {
            need(1);
            return bytes[at++] & 0xff;
        }

        public int i32() throws Malformed {
            need(4);
            int v = (bytes[at] & 0xff) | (bytes[at + 1] & 0xff) << 8 | (bytes[at + 2] & 0xff) << 16 | (bytes[at + 3] & 0xff) << 24;
            at += 4;
            return v;
        }

        public String text() throws Malformed {
            int n = i32();
            need(n);
            String v = new String(bytes, at, n, StandardCharsets.UTF_8);
            at += n;
            return v;
        }

        public Ref object() throws Malformed {
            int id = i32();
            int n = u8();
            if (n > Ref.MOST_DEPTH) {
                throw new Malformed();
            }
            int[] path = new int[n];
            for (int i = 0; i < n; i++) {
                path[i] = i32();
            }
            return id < 0 ? null : new Ref(id, path);
        }

        public boolean more() {
            return at < bytes.length;
        }
    }
}
