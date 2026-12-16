package com.sum.syndeo.runtime;

import java.io.BufferedInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.Socket;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.security.KeyFactory;
import java.security.KeyStore;
import java.security.PrivateKey;
import java.security.cert.X509Certificate;
import java.security.spec.PKCS8EncodedKeySpec;
import java.util.Base64;
import java.util.List;
import java.util.Locale;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.atomic.AtomicInteger;
import javax.net.ssl.KeyManagerFactory;
import javax.net.ssl.SSLContext;
import javax.net.ssl.SSLParameters;
import javax.net.ssl.SSLServerSocket;
import javax.net.ssl.SSLSocket;

/**
 * Stands between a client and the runtime, as a TLS-terminating proxy would, to lose answers on
 * purpose. It presents a certificate the test CA issued for 127.0.0.1, so the client verifies it
 * as it would the runtime; it verifies the runtime's certificate and host name in turn.
 *
 * <p>{@link Mode#PASS} relays; {@link Mode#DROP_ANSWER} relays the request, reads the runtime's
 * whole answer, and hangs up without passing it on; {@link Mode#SILENT} reads the request and
 * says nothing, until the client hangs up.
 */
final class Relay implements AutoCloseable {
    enum Mode {
        PASS,
        DROP_ANSWER,
        SILENT
    }

    private static final int HEAD_LIMIT = 64 * 1024;

    private final SSLServerSocket server;
    private final SSLContext upstream;
    private final String runtimeHost;
    private final int runtimePort;
    private final ExecutorService pool = Executors.newCachedThreadPool(r -> {
        Thread t = new Thread(r, "relay");
        t.setDaemon(true);
        return t;
    });
    private final List<Socket> open = new CopyOnWriteArrayList<>();

    volatile Mode mode = Mode.PASS;
    /** Requests read from clients. */
    final AtomicInteger heard = new AtomicInteger();
    /** Requests the runtime answered. */
    final AtomicInteger forwarded = new AtomicInteger();
    /** Clients that hung up while the relay kept silent. */
    final AtomicInteger hungUp = new AtomicInteger();

    Relay(byte[] certPem, byte[] keyPem, byte[] caPem, URI runtime) throws Exception {
        List<X509Certificate> chain = Trust.certificates(certPem);
        KeyStore store = KeyStore.getInstance(KeyStore.getDefaultType());
        store.load(null, null);
        char[] password = "only-in-memory".toCharArray();
        store.setKeyEntry("relay", privateKey(keyPem), password, chain.toArray(new X509Certificate[0]));
        KeyManagerFactory keys = KeyManagerFactory.getInstance(KeyManagerFactory.getDefaultAlgorithm());
        keys.init(store, password);
        SSLContext context = SSLContext.getInstance("TLS");
        context.init(keys.getKeyManagers(), null, null);
        server = (SSLServerSocket) context.getServerSocketFactory()
                .createServerSocket(0, 50, InetAddress.getByName("127.0.0.1"));
        upstream = Trust.anchoredTo(caPem);
        runtimeHost = runtime.getHost();
        runtimePort = runtime.getPort();
        Thread accept = new Thread(this::accept, "relay-accept");
        accept.setDaemon(true);
        accept.start();
    }

    /** @return {@code https://127.0.0.1:<port>} */
    URI base() {
        return URI.create("https://127.0.0.1:" + server.getLocalPort());
    }

    private static PrivateKey privateKey(byte[] pem) throws Exception {
        String text = new String(pem, StandardCharsets.US_ASCII);
        String begin = "-----BEGIN PRIVATE KEY-----";
        int from = text.indexOf(begin);
        int to = text.indexOf("-----END PRIVATE KEY-----");
        if (from < 0 || to < 0) {
            throw new IllegalArgumentException("not a PKCS #8 private key");
        }
        byte[] der = Base64.getMimeDecoder().decode(text.substring(from + begin.length(), to));
        PKCS8EncodedKeySpec spec = new PKCS8EncodedKeySpec(der);
        for (String algorithm : List.of("EC", "RSA", "Ed25519")) {
            try {
                return KeyFactory.getInstance(algorithm).generatePrivate(spec);
            } catch (java.security.spec.InvalidKeySpecException e) {
                // Try the next.
            }
        }
        throw new IllegalArgumentException("a private key of no algorithm this test knows");
    }

    private void accept() {
        while (!server.isClosed()) {
            try {
                Socket c = server.accept();
                // No test waits on a connection this long; a stray one ends.
                c.setSoTimeout(120_000);
                open.add(c);
                pool.execute(() -> serve(c));
            } catch (IOException e) {
                return;
            }
        }
    }

    private void serve(Socket client) {
        boolean silent = false;
        try (Socket c = client) {
            InputStream in = new BufferedInputStream(c.getInputStream());
            OutputStream out = c.getOutputStream();
            while (true) {
                byte[] head = head(in);
                if (head == null) {
                    return;
                }
                String length = header(head, "content-length");
                byte[] body = in.readNBytes(length == null ? 0 : Integer.parseInt(length.trim()));
                heard.incrementAndGet();
                Mode m = mode;
                if (m == Mode.SILENT) {
                    silent = true;
                    while (in.read() >= 0) {
                        // Say nothing; wait for the client to hang up.
                    }
                    return;
                }
                byte[] answer = forward(head, body);
                forwarded.incrementAndGet();
                if (m == Mode.DROP_ANSWER) {
                    return;
                }
                out.write(answer);
                out.flush();
            }
        } catch (IOException e) {
            // The client went away, or the relay is closing.
        } finally {
            open.remove(client);
            if (silent) {
                hungUp.incrementAndGet();
            }
        }
    }

    /** The runtime's whole answer, as it sent it. */
    private byte[] forward(byte[] head, byte[] body) throws IOException {
        try (SSLSocket s = (SSLSocket) upstream.getSocketFactory().createSocket(runtimeHost, runtimePort)) {
            SSLParameters p = s.getSSLParameters();
            p.setEndpointIdentificationAlgorithm("HTTPS");
            s.setSSLParameters(p);
            s.startHandshake();
            OutputStream out = s.getOutputStream();
            out.write(head);
            out.write(body);
            out.flush();
            InputStream in = new BufferedInputStream(s.getInputStream());
            byte[] answerHead = head(in);
            if (answerHead == null) {
                throw new IOException("the runtime closed without answering");
            }
            ByteArrayOutputStream answer = new ByteArrayOutputStream();
            answer.write(answerHead);
            String chunked = header(answerHead, "transfer-encoding");
            String length = header(answerHead, "content-length");
            if (chunked != null && chunked.toLowerCase(Locale.ROOT).contains("chunked")) {
                while (true) {
                    String size = line(in, answer);
                    int semi = size.indexOf(';');
                    int n = Integer.parseInt((semi < 0 ? size : size.substring(0, semi)).trim(), 16);
                    if (n == 0) {
                        while (!line(in, answer).isEmpty()) {
                            // Trailers.
                        }
                        break;
                    }
                    answer.write(in.readNBytes(n));
                    line(in, answer);
                }
            } else if (length != null) {
                answer.write(in.readNBytes(Integer.parseInt(length.trim())));
            }
            return answer.toByteArray();
        }
    }

    /** A request's or answer's head, through the blank line; null if the stream ended first. */
    private static byte[] head(InputStream in) throws IOException {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        int matched = 0;
        while (matched < 4) {
            int b = in.read();
            if (b < 0) {
                if (out.size() == 0) {
                    return null;
                }
                throw new IOException("the stream ended inside a head");
            }
            out.write(b);
            if (out.size() > HEAD_LIMIT) {
                throw new IOException("a head too long");
            }
            matched = (b == (matched % 2 == 0 ? '\r' : '\n')) ? matched + 1 : (b == '\r' ? 1 : 0);
        }
        return out.toByteArray();
    }

    /** One CR LF line, copied to {@code copy}; returned without its end. */
    private static String line(InputStream in, ByteArrayOutputStream copy) throws IOException {
        ByteArrayOutputStream text = new ByteArrayOutputStream();
        int previous = -1;
        while (true) {
            int b = in.read();
            if (b < 0) {
                throw new IOException("the stream ended inside a chunk");
            }
            copy.write(b);
            if (previous == '\r' && b == '\n') {
                byte[] t = text.toByteArray();
                return new String(t, 0, t.length - 1, StandardCharsets.US_ASCII);
            }
            text.write(b);
            previous = b;
        }
    }

    private static String header(byte[] head, String name) {
        String[] lines = new String(head, StandardCharsets.ISO_8859_1).split("\r\n");
        for (int i = 1; i < lines.length; i++) {
            int colon = lines[i].indexOf(':');
            if (colon > 0 && lines[i].substring(0, colon).trim().equalsIgnoreCase(name)) {
                return lines[i].substring(colon + 1).trim();
            }
        }
        return null;
    }

    /** Stop listening, and close what is still open without waiting for it. */
    @Override
    public void close() throws IOException {
        server.close();
        Thread closing = new Thread(() -> {
            for (Socket s : open) {
                try {
                    s.close();
                } catch (IOException e) {
                    // Going anyway.
                }
            }
        }, "relay-close");
        closing.setDaemon(true);
        closing.start();
        pool.shutdown();
    }
}
