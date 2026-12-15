//! The Swift client (`clients/swift`) run against this runtime.
//!
//! The runtime starts with the mock engine and a certificate a test CA issued.
//! `swift test` then runs the client's own tests with the runtime's address,
//! that CA, a CA that did not issue it, and both tenants' application tokens.
//! Its live suite runs only with those, so this fails if it was skipped.
//!
//! It needs Swift 6 and macOS, so it is ignored by default; CI runs it with
//! `--ignored` on a macOS runner.

#![cfg(target_os = "macos")]

mod support;

use rcgen::{
    date_time_ymd, BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa,
    Issuer, KeyPair, KeyUsagePurpose,
};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};
use support::{Identity, Server};

/// The calendar date `days` after 1970-01-01 (proleptic Gregorian).
fn civil(days: i64) -> (i32, u8, u8) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
    let y = (yoe + era * 400 + i64::from(m <= 2)) as i32;
    (y, m, d)
}

/// Valid from yesterday for 30 days: Apple's TLS policy refuses server
/// certificates valid for too long, which rcgen's defaults are.
fn validity(params: &mut CertificateParams) {
    let today = (SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
        / 86_400) as i64;
    let (y, m, d) = civil(today - 1);
    params.not_before = date_time_ymd(y, m, d);
    let (y, m, d) = civil(today + 30);
    params.not_after = date_time_ymd(y, m, d);
}

fn ca(name: &str) -> (CertificateParams, KeyPair, String) {
    let mut params = CertificateParams::new(Vec::<String>::new()).unwrap();
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    params.key_usages = vec![
        KeyUsagePurpose::KeyCertSign,
        KeyUsagePurpose::CrlSign,
        KeyUsagePurpose::DigitalSignature,
    ];
    params.distinguished_name.push(DnType::CommonName, name);
    validity(&mut params);
    let key = KeyPair::generate().unwrap();
    let pem = params.self_signed(&key).unwrap().pem();
    (params, key, pem)
}

/// The runtime's identity, issued by a test CA, and another CA's certificate.
fn identities() -> (Identity, String) {
    let (params, key, ca_pem) = ca("Syndeo Swift client test CA");
    let issuer = Issuer::new(params, key);
    let mut leaf = CertificateParams::new(vec!["127.0.0.1".to_string()]).unwrap();
    leaf.distinguished_name
        .push(DnType::CommonName, "127.0.0.1");
    leaf.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    leaf.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    validity(&mut leaf);
    let leaf_key = KeyPair::generate().unwrap();
    let cert = leaf.signed_by(&leaf_key, &issuer).unwrap();
    let (_, _, other) = ca("Some other CA");
    (
        Identity {
            cert_pem: cert.pem(),
            key_pem: leaf_key.serialize_pem(),
            ca_pem,
        },
        other,
    )
}

#[test]
fn dates_are_counted_from_1970() {
    assert_eq!(civil(0), (1970, 1, 1));
    assert_eq!(civil(-1), (1969, 12, 31));
    assert_eq!(civil(19_783), (2024, 3, 1));
    assert_eq!(civil(20_801), (2026, 12, 14));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "builds and runs clients/swift against this runtime; needs Swift 6 (CI runs it with --ignored)"]
async fn the_swift_client_works_against_the_runtime() {
    let (identity, other_ca) = identities();
    let ca_pem = identity.ca_pem.clone();
    let server = Server::start_with_identity("mock", vec![], vec![], vec![], identity);
    let ca = server.dir.path().join("ca.pem");
    let other = server.dir.path().join("other-ca.pem");
    std::fs::write(&ca, ca_pem).unwrap();
    std::fs::write(&other, other_ca).unwrap();
    let (ta, tb) = server.tokens();
    let mut cmd = Command::new("swift");
    cmd.args(["test", "--package-path"])
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/../../clients/swift"))
        .arg("--scratch-path")
        .arg(concat!(env!("CARGO_TARGET_TMPDIR"), "/swift-client"))
        .env("SYNDEO_TEST_BASE", &server.base)
        .env("SYNDEO_TEST_CA", &ca)
        .env("SYNDEO_TEST_OTHER_CA", &other)
        .env("SYNDEO_TEST_APP_A", ta)
        .env("SYNDEO_TEST_APP_B", tb);
    // Xcode's toolchain finds Swift Testing by itself; the Command Line
    // Tools keep it where the compiler and loader must be told.
    let developer = Command::new("xcode-select").arg("-p").output().unwrap();
    let developer = String::from_utf8_lossy(&developer.stdout).trim().to_owned();
    let frameworks = format!("{developer}/Library/Developer/Frameworks");
    if std::path::Path::new(&frameworks)
        .join("Testing.framework")
        .exists()
    {
        let libs = format!("{developer}/Library/Developer/usr/lib");
        cmd.args(["-Xswiftc", "-F", "-Xswiftc", &frameworks]);
        for dir in [&frameworks, &libs] {
            cmd.args(["-Xlinker", "-rpath", "-Xlinker", dir]);
        }
    }
    let out = tokio::task::spawn_blocking(move || cmd.output())
        .await
        .unwrap()
        .expect("swift, from a Swift 6 toolchain");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    println!("{text}");
    assert!(out.status.success(), "swift test failed");
    assert!(
        text.contains("Suite \"against the runtime\" passed"),
        "the live suite did not pass"
    );
    assert!(!text.contains("skipped"), "a test was skipped");
}
