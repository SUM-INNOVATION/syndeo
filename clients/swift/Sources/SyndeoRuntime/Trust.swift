import Foundation
import Security

/// Certificates the client trusts as anchors, read from PEM.
enum PEM {
    /// Every `CERTIFICATE` block in `pem`.
    static func certificates(_ pem: Data) throws -> [SecCertificate] {
        guard let text = String(data: pem, encoding: .utf8) else {
            throw RuntimeError.notReady("the CA certificates are not text")
        }
        var out: [SecCertificate] = []
        var body: String?
        for raw in text.split(whereSeparator: \.isNewline) {
            let line = raw.trimmingCharacters(in: .whitespaces)
            if line == "-----BEGIN CERTIFICATE-----" {
                body = ""
            } else if line == "-----END CERTIFICATE-----" {
                guard let b = body, let der = Data(base64Encoded: b),
                    let cert = SecCertificateCreateWithData(nil, der as CFData)
                else {
                    throw RuntimeError.notReady("a CA certificate could not be read")
                }
                out.append(cert)
                body = nil
            } else if body != nil {
                body! += line
            }
        }
        if out.isEmpty {
            throw RuntimeError.notReady("no CA certificate in the PEM given")
        }
        return out
    }
}

/// Server trust for a deployment with its own CA.
///
/// With anchors, the server's chain must lead to one of them, and only to
/// them; the system's roots are not consulted. The host name is checked as
/// always (`SecPolicyCreateSSL`). Without anchors, the system decides.
final class TrustDelegate: NSObject, URLSessionTaskDelegate, @unchecked Sendable {
    // Immutable after init, so sharing it between URLSession's threads is safe.
    private let anchors: [SecCertificate]?

    init(anchors: [SecCertificate]?) {
        self.anchors = anchors
    }

    func urlSession(
        _ session: URLSession, didReceive challenge: URLAuthenticationChallenge,
        completionHandler: @escaping @Sendable (URLSession.AuthChallengeDisposition, URLCredential?) -> Void
    ) {
        decide(challenge, completionHandler)
    }

    /// Streaming tasks (`bytes(for:)`) ask the task's delegate, not the
    /// session's; without this they fall back to the system's trust.
    func urlSession(
        _ session: URLSession, task: URLSessionTask, didReceive challenge: URLAuthenticationChallenge,
        completionHandler: @escaping @Sendable (URLSession.AuthChallengeDisposition, URLCredential?) -> Void
    ) {
        decide(challenge, completionHandler)
    }

    private func decide(
        _ challenge: URLAuthenticationChallenge,
        _ completionHandler: @escaping @Sendable (URLSession.AuthChallengeDisposition, URLCredential?) -> Void
    ) {
        let space = challenge.protectionSpace
        guard space.authenticationMethod == NSURLAuthenticationMethodServerTrust,
            let trust = space.serverTrust
        else {
            completionHandler(.performDefaultHandling, nil)
            return
        }
        guard let anchors else {
            completionHandler(.performDefaultHandling, nil)
            return
        }
        let policy = SecPolicyCreateSSL(true, space.host as CFString)
        guard SecTrustSetPolicies(trust, policy) == errSecSuccess,
            SecTrustSetAnchorCertificates(trust, anchors as CFArray) == errSecSuccess,
            SecTrustSetAnchorCertificatesOnly(trust, true) == errSecSuccess
        else {
            completionHandler(.cancelAuthenticationChallenge, nil)
            return
        }
        var error: CFError?
        if SecTrustEvaluateWithError(trust, &error) {
            completionHandler(.useCredential, URLCredential(trust: trust))
        } else {
            completionHandler(.cancelAuthenticationChallenge, nil)
        }
    }
}
