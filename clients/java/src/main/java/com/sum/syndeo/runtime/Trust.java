package com.sum.syndeo.runtime;

import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.security.GeneralSecurityException;
import java.security.KeyStore;
import java.security.cert.Certificate;
import java.security.cert.CertificateFactory;
import java.security.cert.X509Certificate;
import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import javax.net.ssl.SSLContext;
import javax.net.ssl.SSLParameters;
import javax.net.ssl.TrustManagerFactory;

/**
 * How the client verifies the runtime: the JDK's own TLS (JSSE) with PKIX path validation, and
 * the host name checked against the certificate (endpoint identification {@code HTTPS}). Nothing
 * here accepts a certificate the platform would refuse.
 */
final class Trust {
    private Trust() {}

    /** The JDK's default context: the system's trusted CAs. */
    static SSLContext system() {
        try {
            return SSLContext.getDefault();
        } catch (GeneralSecurityException e) {
            throw new IllegalStateException("the JDK has no default TLS context", e);
        }
    }

    /**
     * A context trusting exactly the CA certificates in {@code pem}, and no others: the system's
     * CAs are not consulted.
     */
    static SSLContext anchoredTo(byte[] pem) {
        List<X509Certificate> anchors = certificates(pem);
        try {
            KeyStore store = KeyStore.getInstance(KeyStore.getDefaultType());
            store.load(null, null);
            for (int i = 0; i < anchors.size(); i++) {
                store.setCertificateEntry("anchor-" + i, anchors.get(i));
            }
            TrustManagerFactory tmf =
                    TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm());
            tmf.init(store);
            SSLContext context = SSLContext.getInstance("TLS");
            context.init(null, tmf.getTrustManagers(), null);
            return context;
        } catch (GeneralSecurityException | IOException e) {
            throw new IllegalStateException("the JDK could not make a TLS context", e);
        }
    }

    /** The certificates in a PEM document; at least one, and nothing else. */
    static List<X509Certificate> certificates(byte[] pem) {
        Collection<? extends Certificate> found;
        try {
            found = CertificateFactory.getInstance("X.509")
                    .generateCertificates(new ByteArrayInputStream(pem));
        } catch (GeneralSecurityException e) {
            throw new IllegalArgumentException("not PEM certificates: " + e.getMessage(), e);
        }
        List<X509Certificate> out = new ArrayList<>();
        for (Certificate c : found) {
            if (!(c instanceof X509Certificate x)) {
                throw new IllegalArgumentException("not an X.509 certificate");
            }
            out.add(x);
        }
        if (out.isEmpty()) {
            throw new IllegalArgumentException("no certificate in the PEM");
        }
        return out;
    }

    /** The parameters for every connection: the host name is checked, always. */
    static SSLParameters parameters(SSLContext context) {
        SSLParameters p = context.getDefaultSSLParameters();
        p.setEndpointIdentificationAlgorithm("HTTPS");
        return p;
    }
}
