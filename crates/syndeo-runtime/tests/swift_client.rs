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

use std::process::Command;
use support::{tls, Server};

#[tokio::test(flavor = "multi_thread")]
#[ignore = "builds and runs clients/swift against this runtime; needs Swift 6 (CI runs it with --ignored)"]
async fn the_swift_client_works_against_the_runtime() {
    let issued = tls::issue("Syndeo Swift client test CA");
    let (identity, other_ca) = (issued.identity, issued.other_ca);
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
