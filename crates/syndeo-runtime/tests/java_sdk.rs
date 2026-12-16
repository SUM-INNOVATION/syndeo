//! The Java SDK as delivered, used by a project of its own
//! (`clients/java-consumer`) against this runtime serving the mock engine.
//!
//! The consumer is compiled with the JDK's javac against the SDK's jar, as
//! `clients/java/BuildSdk.java` left it in `SYNDEO_TEST_SDK`, and the SDK's
//! dependencies in `SYNDEO_TEST_SDK_DEPS`, then run with the JDK's java,
//! once for each JDK in `SYNDEO_TEST_JAVA_HOMES` (separated by `:`).
//!
//! With `SYNDEO_TEST_CONSUMER_IMAGE`, both run in a container of that image,
//! with the JDK, the jars and the consumer's source mounted read-only, and
//! the host's network, so that the consumer reaches this runtime on
//! 127.0.0.1. First the image is checked to have no Python: no `python`,
//! `python2` or `python3` command, and no file named `python*`. CI gives it
//! Debian's slim image. Without one, javac and java run here, with an empty
//! environment but for the consumer's three variables.
//!
//! This fails unless the consumer compiles with every lint warning an error,
//! runs to the end, and says it did each step.
//!
//! It needs the built SDK and JDKs, so it is ignored by default; CI runs it
//! with `--ignored`.

mod support;

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use support::{tls, Server};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

/// The lines the consumer prints, in order, each at the start of a line.
const SAID: [&str; 7] = [
    "consumer: engine mock",
    "consumer: one session for one key, sent twice",
    "consumer: typed into the mock's form, and verified it",
    "consumer: a PNG frame, 640x400",
    "consumer: completed, and the stream said it ended",
    "consumer: deleted, profile removed",
    "consumer: done",
];

/// `version` in clients/java/sdk.properties.
fn version() -> String {
    let text = std::fs::read_to_string(format!("{ROOT}/clients/java/sdk.properties")).unwrap();
    text.lines()
        .find_map(|l| l.strip_prefix("version="))
        .expect("sdk.properties has no version")
        .trim()
        .to_owned()
}

/// The jars deps.lock pins for the SDK (role `sdk`).
fn sdk_dependencies() -> Vec<String> {
    let text = std::fs::read_to_string(format!("{ROOT}/clients/java/deps.lock")).unwrap();
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let fields: Vec<&str> = l.split_whitespace().collect();
            (fields.first() == Some(&"sdk")).then(|| fields[1].to_owned())
        })
        .collect()
}

/// Whether `said` has each of `SAID`'s lines, in order.
fn says_each_step(said: &str) -> Result<(), String> {
    let lines: Vec<&str> = said.lines().map(str::trim_end).collect();
    let mut at = 0;
    for want in SAID {
        match lines[at..].iter().position(|l| l.starts_with(want)) {
            Some(i) => at += i + 1,
            None => return Err(format!("the consumer did not say \"{want}\" (in order)")),
        }
    }
    Ok(())
}

#[test]
fn the_harness_reads_the_sdk_and_the_consumer() {
    let v = version();
    assert!(!v.is_empty() && !v.contains(char::is_whitespace), "{v:?}");
    let deps = sdk_dependencies();
    assert_eq!(deps.len(), 3, "{deps:?}");
    assert!(deps.iter().all(|d| d.starts_with("jackson-")), "{deps:?}");
    let all = SAID.join("\n");
    assert!(says_each_step(&format!("consumer: Java 21\n{all}\n")).is_ok());
    let mut swapped = SAID.to_vec();
    swapped.swap(1, 2);
    assert!(says_each_step(&swapped.join("\n")).is_err());
    assert!(says_each_step(&SAID[..6].join("\n")).is_err());
}

/// Where the consumer's things are, as its JDK sees them.
struct Places {
    jdk: String,
    sdk: String,
    deps: String,
    source: String,
    work: String,
    files: String,
}

struct Mounts<'a> {
    image: &'a str,
    jdk: &'a str,
    sdk: &'a Path,
    deps: &'a Path,
    source: &'a Path,
    work: &'a Path,
    files: &'a Path,
}

/// Run `argv` with `vars` set, here or in the container.
async fn run(
    argv: Vec<String>,
    vars: Vec<(&'static str, String)>,
    mounts: Option<&Mounts<'_>>,
) -> Output {
    let mut cmd = match mounts {
        Some(m) => {
            let meta = std::fs::metadata(m.work).unwrap();
            let mut c = Command::new("docker");
            c.args(["run", "--rm", "--network", "host"])
                .arg("--user")
                .arg(format!("{}:{}", meta.uid(), meta.gid()))
                .args(["-e", "HOME=/tmp"]);
            for (from, to, mode) in [
                (Path::new(m.jdk), "/jdk", "ro"),
                (m.sdk, "/sdk", "ro"),
                (m.deps, "/deps", "ro"),
                (m.source, "/consumer", "ro"),
                (m.work, "/work", "rw"),
                (m.files, "/files", "ro"),
            ] {
                c.arg("-v").arg(format!("{}:{to}:{mode}", from.display()));
            }
            for (name, value) in &vars {
                // Passed through by name, from this process's environment
                // for docker: the value is not on docker's command line.
                c.arg("-e").arg(name);
                c.env(name, value);
            }
            c.arg(m.image).args(&argv);
            c
        }
        None => {
            let mut c = Command::new(&argv[0]);
            c.args(&argv[1..]).env_clear().envs(vars);
            c
        }
    };
    tokio::task::spawn_blocking(move || cmd.output())
        .await
        .unwrap()
        .expect("javac, java or docker")
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set"))
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the SDK as BuildSdk.java builds it (SYNDEO_TEST_SDK, SYNDEO_TEST_SDK_DEPS) and JDKs (SYNDEO_TEST_JAVA_HOMES); CI runs it with --ignored"]
async fn the_delivered_sdk_works_in_a_project_of_its_own() {
    let sdk = PathBuf::from(env("SYNDEO_TEST_SDK"));
    let deps = PathBuf::from(env("SYNDEO_TEST_SDK_DEPS"));
    let homes: Vec<String> = env("SYNDEO_TEST_JAVA_HOMES")
        .split(':')
        .filter(|h| !h.is_empty())
        .map(str::to_owned)
        .collect();
    assert!(!homes.is_empty(), "no JDK in SYNDEO_TEST_JAVA_HOMES");
    let image = std::env::var("SYNDEO_TEST_CONSUMER_IMAGE")
        .ok()
        .filter(|i| !i.is_empty());

    // What BuildSdk.java delivers: three jars, their sums, the license and
    // the dependencies, and no jar of anyone else's.
    let v = version();
    let jar = format!("syndeo-runtime-client-{v}.jar");
    let jars = [
        jar.clone(),
        format!("syndeo-runtime-client-{v}-sources.jar"),
        format!("syndeo-runtime-client-{v}-javadoc.jar"),
    ];
    for name in jars
        .iter()
        .map(String::as_str)
        .chain(["SHA256SUMS", "LICENSE", "DEPENDENCIES.md"])
    {
        assert!(
            sdk.join(name).is_file(),
            "{name} is not in {}",
            sdk.display()
        );
    }
    let sums = std::fs::read_to_string(sdk.join("SHA256SUMS")).unwrap();
    for name in &jars {
        assert!(
            sums.lines().any(|l| l.ends_with(&format!("  {name}"))),
            "SHA256SUMS does not list {name}"
        );
    }
    let delivered: Vec<String> = std::fs::read_dir(&sdk)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".jar"))
        .collect();
    assert_eq!(delivered.len(), 3, "jars delivered: {delivered:?}");
    let dependencies = sdk_dependencies();
    for d in &dependencies {
        assert!(deps.join(d).is_file(), "{d} is not in {}", deps.display());
    }

    if let Some(image) = &image {
        let probe = "for p in python python2 python3; do command -v \"$p\"; done; \
                     find / -xdev \\( -type f -o -type l \\) -name 'python*' -print 2>/dev/null; true";
        let out = Command::new("docker")
            .args(["run", "--rm", image, "/bin/sh", "-c", probe])
            .output()
            .expect("docker");
        assert!(
            out.status.success(),
            "the image did not run: {}",
            text(&out)
        );
        let found = String::from_utf8_lossy(&out.stdout);
        assert!(
            found.trim().is_empty(),
            "{image} has Python, or something named for it: {found}"
        );
        println!("{image}: no python, python2 or python3, and no file named python*");
    }

    let issued = tls::issue("Syndeo Java SDK consumer test CA");
    let ca_pem = issued.identity.ca_pem.clone();
    let server = Server::start_with_identity("mock", vec![], vec![], vec![], issued.identity);
    let dir = server.dir.path().to_owned();
    std::fs::write(dir.join("ca.pem"), &ca_pem).unwrap();
    let token = server.tokens().0.to_owned();
    let source = PathBuf::from(format!("{ROOT}/clients/java-consumer/src"));

    for (i, home) in homes.iter().enumerate() {
        let work = dir.join(format!("consumer-{i}"));
        std::fs::create_dir_all(work.join("classes")).unwrap();
        let at = match image {
            Some(_) => Places {
                jdk: "/jdk".into(),
                sdk: "/sdk".into(),
                deps: "/deps".into(),
                source: "/consumer".into(),
                work: "/work".into(),
                files: "/files".into(),
            },
            None => Places {
                jdk: home.clone(),
                sdk: sdk.display().to_string(),
                deps: deps.display().to_string(),
                source: source.display().to_string(),
                work: work.display().to_string(),
                files: dir.display().to_string(),
            },
        };
        let mounts = image.as_deref().map(|image| Mounts {
            image,
            jdk: home,
            sdk: &sdk,
            deps: &deps,
            source: &source,
            work: &work,
            files: &dir,
        });
        let mut class_path = vec![format!("{}/{jar}", at.sdk)];
        class_path.extend(dependencies.iter().map(|d| format!("{}/{d}", at.deps)));
        let class_path = class_path.join(":");

        let javac = vec![
            format!("{}/bin/javac", at.jdk),
            "--release".into(),
            "17".into(),
            "-encoding".into(),
            "UTF-8".into(),
            "-Xlint:all".into(),
            "-Werror".into(),
            "-d".into(),
            format!("{}/classes", at.work),
            "-cp".into(),
            class_path.clone(),
            format!("{}/example/Consumer.java", at.source),
        ];
        let out = run(javac, vec![], mounts.as_ref()).await;
        println!("{home}: javac: {}", text(&out));
        assert!(
            out.status.success(),
            "{home}: the consumer does not compile cleanly"
        );

        let java = vec![
            format!("{}/bin/java", at.jdk),
            "-cp".into(),
            format!("{}/classes:{class_path}", at.work),
            "example.Consumer".into(),
        ];
        let vars = vec![
            ("SYNDEO_BASE", server.base.clone()),
            ("SYNDEO_CA", format!("{}/ca.pem", at.files)),
            ("SYNDEO_TOKEN", token.clone()),
        ];
        let out = run(java, vars, mounts.as_ref()).await;
        let said = text(&out);
        println!("{home}:\n{said}");
        assert!(out.status.success(), "{home}: the consumer failed");
        if let Err(e) = says_each_step(&String::from_utf8_lossy(&out.stdout)) {
            panic!("{home}: {e}");
        }
    }
}
