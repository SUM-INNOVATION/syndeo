package com.sum.syndeo.runtime;

/** Test data. */
final class Fixtures {
    private Fixtures() {}

    /**
     * A CA certificate whose key was discarded when it was made, with openssl: something to anchor
     * a client to that no server can present.
     */
    static final String SOME_CA = """
            -----BEGIN CERTIFICATE-----
            MIIBbjCCARSgAwIBAgIJAKkMJ4NvQsZhMAoGCCqGSM49BAMCMCoxKDAmBgNVBAMM
            H1N5bmRlbyBKYXZhIGNsaWVudCB1bml0IHRlc3QgQ0EwHhcNMjYxMjE2MDAwODAw
            WhcNNDYxMjExMDAwODAwWjAqMSgwJgYDVQQDDB9TeW5kZW8gSmF2YSBjbGllbnQg
            dW5pdCB0ZXN0IENBMFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAE4+PUnm9yUnH4
            14yOS9VDV3qrTlxr58olOpmKi4Ivd//x50pm2lMnqET22xJ43KRUfRa4TbifSPkN
            eyN+5NPR5KMjMCEwDwYDVR0TAQH/BAUwAwEB/zAOBgNVHQ8BAf8EBAMCAQYwCgYI
            KoZIzj0EAwIDSAAwRQIhANFpfiQsCOwGHMM7tAm42K3c37Rlr4LZcIscQ88M1Hw0
            AiB/1N++xx+P1+b1qwQuI/4O4j1/pP+qhXptwaqeV7Xv+g==
            -----END CERTIFICATE-----
            """;
}
