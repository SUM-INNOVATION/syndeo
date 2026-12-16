# Syndeo runtime client for Java: dependencies and licenses

This file is packaged in each of the SDK's jars as `META-INF/DEPENDENCIES.md`
and published beside them. `BuildSdk.java` checks that it names every
dependency `deps.lock` pins for the SDK, with the same SHA-256.

## What using the SDK needs

A Java runtime, 17 or later, and these three jars on the class path. They are
not bundled into the SDK's jar. Nothing else: no Python, no Kotlin, no native
code, no local server and no browser. The SDK starts no programs (its build
fails if any class refers to `java.lang.Process`). The browser runtime it
talks to runs separately, on a server.

| File | Maven coordinates | License | SHA-256 |
|---|---|---|---|
| jackson-databind-3.3.1.jar | `tools.jackson.core:jackson-databind:3.3.1` | Apache-2.0 | `da2c7a89502cec02cbfaa725a27ea7fe7b3668f01040f1fd8be0de739b7994a0` |
| jackson-core-3.3.1.jar | `tools.jackson.core:jackson-core:3.3.1` | Apache-2.0, with bundled MIT and Apache-2.0 code (below) | `8a5fb3771f8ead7123bde52b5cf8d704e2e528547f0a67a1cf12b459971226eb` |
| jackson-annotations-2.23.jar | `com.fasterxml.jackson.core:jackson-annotations:2.23` | Apache-2.0 | `e5b60c3088e0887b290ff9226394354589a1dad583743944b7f5538661056b4c` |

- **Source.** All three come from Maven Central, signed by FasterXML's key
  `28118C070CB22A0175A2E8D43D12CA2AC19F3181`.
- **jackson-core bundles three other works, shaded:**
  - FastDoubleParser (Werner Randelshofer, MIT, with third-party code under
    its own licenses);
  - a Java port of jsoniter-scala's number formatting (Andriy Plokhotnyuk,
    MIT);
  - the xjb algorithm's reference implementation (Xiang JunBo, Wang TieJun,
    Apache-2.0).
- **Notices.** Each jar carries its own `META-INF/LICENSE` and
  `META-INF/NOTICE`, and jackson-core carries the bundled works' licenses.
  They come with the jars when you fetch them.
- **Fetching.** `java BuildSdk.java deps DIR` fetches the three jars with the
  JDK alone and checks each SHA-256 (README.md). A Maven or Gradle build can
  name the coordinates instead. Either way, check the SHA-256s above.

## What only the tests use (never shipped, never packaged)

| File | What | License |
|---|---|---|
| junit-platform-console-standalone-6.1.3.jar | JUnit 6 and its console launcher | EPL-2.0. It bundles JUnit 4.13.2 (EPL-1.0), Hamcrest 1.3 (BSD-3-Clause), opentest4j and apiguardian (Apache-2.0), open-test-reporting (Apache-2.0), picocli (Apache-2.0) and FastCSV (MIT). It also holds ten classes JUnit compiled from Kotlin, and no Kotlin library. They are present in the jar. The tests load none of them, which CI checks on every run. |

The JDKs CI builds and tests with are Azul Zulu builds of OpenJDK 17 and 21
(GPL-2.0 with the Classpath Exception). They are not part of the SDK.

## The SDK's own license

The repository's `LICENSE` (MIT) is packaged as `META-INF/LICENSE`.
`docs/runtime/licensing.md` records an open question for the founder and
counsel: `Cargo.toml` declares `MIT OR Apache-2.0`, and the repository holds
only the MIT text.
