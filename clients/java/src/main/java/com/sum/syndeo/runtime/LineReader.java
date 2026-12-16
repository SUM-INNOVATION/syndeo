package com.sum.syndeo.runtime;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;

/**
 * Lines of an event stream: each ends at CR LF, LF or CR, as server-sent events define. A line
 * longer than the limit fails the stream rather than growing without bound. A line the stream
 * ends in the middle of is dropped, as the specification says.
 */
final class LineReader {
    private final InputStream in;
    private final int limit;
    private final byte[] buffer = new byte[16 * 1024];
    private final ByteArrayOutputStream line = new ByteArrayOutputStream();
    private int pos;
    private int len;
    private boolean afterCr;
    private boolean first = true;

    LineReader(InputStream in, int limit) {
        this.in = in;
        this.limit = limit;
    }

    /** The next line, without its end; null at the end of the stream. */
    String next() throws IOException {
        line.reset();
        while (true) {
            if (pos == len) {
                int n = in.read(buffer, 0, buffer.length);
                if (n < 0) {
                    return null;
                }
                pos = 0;
                len = n;
                continue;
            }
            byte b = buffer[pos++];
            if (afterCr) {
                afterCr = false;
                if (b == '\n') {
                    continue;
                }
            }
            if (b == '\n') {
                return text();
            }
            if (b == '\r') {
                afterCr = true;
                return text();
            }
            if (line.size() >= limit) {
                throw new IOException("a line longer than " + limit + " bytes");
            }
            line.write(b);
        }
    }

    private String text() {
        String s = line.toString(StandardCharsets.UTF_8);
        if (first) {
            first = false;
            if (s.startsWith("\uFEFF")) {
                s = s.substring(1);
            }
        }
        return s;
    }
}
