//! The Java client (`clients/java`) run against this runtime.
//!
//! The runtime starts with the mock engine and a certificate a test CA issued.
//! `clients/java/build.py test --live` then compiles the client and runs its
//! unit tests and its live suite, once for each JDK in
//! `SYNDEO_TEST_JAVA_HOMES` (separated by `:`), with the runtime's address,
//! that CA, a CA that did not issue it, a second identity the CA issued (for
//! a relay the live suite puts between client and runtime), and both tenants'
//! application tokens.
//!
//! This fails unless, for every JDK:
//! - `LiveTest.java` declares exactly the tests in [`REQUIRED`]: a test that
//!   loses its `@Test` stops being declared, and is caught here;
//! - JUnit reports no test or container failed, aborted or skipped;
//! - every required live test ran and passed: the suite records each one
//!   that passed, and the two lists must be equal;
//! - JUnit's run loaded none of the classes in its jar that were compiled
//!   from Kotlin, and none of Kotlin's own (`build.py` reads the JVM's
//!   class-loading log), while the log shows JUnit's classes loading.
//!
//! It needs JDKs, so it is ignored by default; CI runs it with `--ignored`.
//! `SYNDEO_TEST_JAVA_CLIENT` names another copy of `clients/java` to build
//! and run: ci/runtime/java-mutants.py runs each mutant in a copy of its own.

mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;
use support::{tls, Server};

const CLIENT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../clients/java");

/// The live tests that must run and pass, every one, on every JDK.
const REQUIRED: [&str; 14] = [
    "aDroppedViewDisconnectsItsHolder",
    "aLostAnswerIsRetriedWithTheSameKey",
    "aSilentRuntimeTimesOut",
    "cancellationLetsGo",
    "closingAStreamFreesItsPlace",
    "completingEndsTheStreams",
    "otherAuthoritiesAreRefused",
    "privateModeWithholdsThePage",
    "sessionsAreKeyedAndTenantBound",
    "streamsHaveConnectionsOfTheirOwn",
    "takeoverFencesTheAgent",
    "theHostNameIsChecked",
    "theMockIsNamed",
    "theRuntimesDeadlineAnswersTimeout",
];

fn client_dir() -> String {
    std::env::var("SYNDEO_TEST_JAVA_CLIENT").unwrap_or_else(|_| CLIENT.to_owned())
}

#[test]
fn dates_are_counted_from_1970() {
    assert_eq!(tls::civil(0), (1970, 1, 1));
    assert_eq!(tls::civil(-1), (1969, 12, 31));
    assert_eq!(tls::civil(19_783), (2024, 3, 1));
    assert_eq!(tls::civil(20_801), (2026, 12, 14));
}

/// The methods of `source` annotated `@Test`.
fn declared_tests(source: &str) -> BTreeSet<String> {
    let lines: Vec<&str> = source.lines().map(str::trim).collect();
    let mut out = BTreeSet::new();
    for (i, line) in lines.iter().enumerate() {
        let Some(rest) = line.strip_prefix("void ") else {
            continue;
        };
        let Some((name, _)) = rest.split_once('(') else {
            continue;
        };
        if lines[i.saturating_sub(3)..i].contains(&"@Test") {
            out.insert(name.to_owned());
        }
    }
    out
}

/// `build.py`'s `class-loading` line, `name=count` by name.
fn class_loading(text: &str) -> BTreeMap<String, u64> {
    let mut out = BTreeMap::new();
    for line in text.lines() {
        let Some(rest) = line.trim().strip_prefix("build.py: class-loading ") else {
            continue;
        };
        for pair in rest.split_whitespace() {
            if let Some((k, v)) = pair.split_once('=') {
                if let Ok(n) = v.parse() {
                    out.insert(k.to_owned(), n);
                }
            }
        }
    }
    out
}

/// JUnit's summary, `[  14 tests successful  ]` and so on, by (kind, state).
fn summary(text: &str) -> BTreeMap<(String, String), u64> {
    let mut out = BTreeMap::new();
    for line in text.lines() {
        let Some(inner) = line
            .trim()
            .strip_prefix('[')
            .and_then(|l| l.strip_suffix(']'))
        else {
            continue;
        };
        let words: Vec<&str> = inner.split_whitespace().collect();
        if let [n, kind @ ("tests" | "containers"), state] = words[..] {
            if let Ok(n) = n.parse() {
                out.insert((kind.to_owned(), state.to_owned()), n);
            }
        }
    }
    out
}

#[test]
fn the_harness_reads_what_junit_and_the_suite_say() {
    let source = "class T {\n    @Test\n    @DisplayName(\"x\")\n    void first() {}\n\n    void helper() {}\n    @Test\n    void second() throws Exception {\n";
    assert_eq!(
        declared_tests(source),
        BTreeSet::from(["first".to_owned(), "second".to_owned()])
    );
    let text = "Test run finished after 12 ms\n[         3 containers found      ]\n[         0 tests skipped         ]\n[        14 tests successful      ]\n";
    let s = summary(text);
    assert_eq!(s[&("tests".to_owned(), "successful".to_owned())], 14);
    assert_eq!(s[&("containers".to_owned(), "found".to_owned())], 3);
    assert_eq!(s[&("tests".to_owned(), "skipped".to_owned())], 0);
    let c = class_loading("+ javac\nbuild.py: class-loading kotlin_compiled_in_junit=10 kotlin_compiled_loaded=0 junit_loaded=812\n");
    assert_eq!(c["kotlin_compiled_in_junit"], 10);
    assert_eq!(c["kotlin_compiled_loaded"], 0);
    assert_eq!(c["junit_loaded"], 812);
    assert!(!c.contains_key("kotlin_stdlib_loaded"));
    let required: BTreeSet<String> = REQUIRED.iter().map(|n| n.to_string()).collect();
    assert_eq!(
        required.len(),
        REQUIRED.len(),
        "REQUIRED names a test twice"
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "builds and runs clients/java against this runtime; needs JDKs in SYNDEO_TEST_JAVA_HOMES (CI runs it with --ignored)"]
async fn the_java_client_works_against_the_runtime() {
    let homes = std::env::var("SYNDEO_TEST_JAVA_HOMES")
        .expect("SYNDEO_TEST_JAVA_HOMES: the JDKs to test with, separated by ':'");
    let homes: Vec<String> = homes
        .split(':')
        .filter(|h| !h.is_empty())
        .map(str::to_owned)
        .collect();
    assert!(!homes.is_empty(), "no JDK in SYNDEO_TEST_JAVA_HOMES");

    let client = client_dir();
    let live_source = std::fs::read_to_string(format!(
        "{client}/src/test/java/com/sum/syndeo/runtime/LiveTest.java"
    ))
    .unwrap();
    let declared = declared_tests(&live_source);
    let required: BTreeSet<String> = REQUIRED.iter().map(|n| n.to_string()).collect();
    assert_eq!(
        declared, required,
        "LiveTest.java does not declare exactly the required live tests"
    );

    let issued = tls::issue("Syndeo Java client test CA");
    let ca_pem = issued.identity.ca_pem.clone();
    let server = Server::start_with_identity("mock", vec![], vec![], vec![], issued.identity);
    let dir = server.dir.path().to_owned();
    let files = [
        ("ca.pem", ca_pem),
        ("other-ca.pem", issued.other_ca),
        ("relay-cert.pem", issued.second_cert),
        ("relay-key.pem", issued.second_key),
    ];
    for (name, pem) in &files {
        std::fs::write(dir.join(name), pem).unwrap();
    }
    let (ta, tb) = server.tokens();

    for (i, home) in homes.iter().enumerate() {
        let ran = dir.join(format!("ran-{i}.txt"));
        let mut cmd = Command::new("python3");
        cmd.arg("-I")
            .arg(format!("{client}/build.py"))
            .args(["test", "--live"])
            .env("JAVA_HOME", home)
            .env("SYNDEO_TEST_BASE", &server.base)
            .env("SYNDEO_TEST_CA", dir.join("ca.pem"))
            .env("SYNDEO_TEST_OTHER_CA", dir.join("other-ca.pem"))
            .env("SYNDEO_TEST_RELAY_CERT", dir.join("relay-cert.pem"))
            .env("SYNDEO_TEST_RELAY_KEY", dir.join("relay-key.pem"))
            .env("SYNDEO_TEST_APP_A", ta)
            .env("SYNDEO_TEST_APP_B", tb)
            .env("SYNDEO_TEST_RAN", &ran);
        let out = tokio::task::spawn_blocking(move || cmd.output())
            .await
            .unwrap()
            .expect("python3");
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        println!("{text}");
        assert!(
            out.status.success(),
            "{home}: the Java client's tests failed"
        );

        let s = summary(&text);
        let count = |kind: &str, state: &str| {
            *s.get(&(kind.to_owned(), state.to_owned()))
                .unwrap_or_else(|| panic!("{home}: JUnit's summary has no {kind} {state}"))
        };
        for kind in ["tests", "containers"] {
            for state in ["failed", "aborted", "skipped"] {
                assert_eq!(count(kind, state), 0, "{home}: {kind} {state}");
            }
        }
        assert!(
            count("tests", "found") > declared.len() as u64,
            "{home}: unit tests missing"
        );
        assert_eq!(
            count("tests", "successful"),
            count("tests", "found"),
            "{home}"
        );

        let passed: BTreeSet<String> = std::fs::read_to_string(&ran)
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect();
        assert_eq!(
            passed, required,
            "{home}: the live tests that passed are not all those required"
        );

        let loading = class_loading(&text);
        let fact = |name: &str| {
            *loading
                .get(name)
                .unwrap_or_else(|| panic!("{home}: build.py's class-loading line has no {name}"))
        };
        assert!(
            fact("kotlin_compiled_in_junit") > 0,
            "{home}: no Kotlin-compiled class found in JUnit's jar, which has some"
        );
        assert!(
            fact("junit_loaded") > 0,
            "{home}: the class-loading log shows no class of JUnit's loading"
        );
        assert_eq!(
            fact("kotlin_compiled_loaded"),
            0,
            "{home}: JUnit's Kotlin-compiled classes were loaded"
        );
        assert_eq!(
            fact("kotlin_stdlib_loaded"),
            0,
            "{home}: Kotlin's own classes were loaded"
        );
    }
}
