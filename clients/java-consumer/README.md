# A project of a customer's, using the Java SDK

This directory stands for a customer's own Java project. It uses the SDK
only as delivered: the SDK's jar and the three Jackson jars it needs. It
cannot see the SDK's sources. CI builds and runs it with a JDK alone,
against the runtime serving the mock engine
(`crates/syndeo-runtime/tests/java_sdk.rs`). The container it runs in has no
Python.

The client device needs a Java runtime, 17 or later, and these jars.
- **No Python.** Nothing here runs or needs it.
- **No browser, and no local server.** The browser runtime runs separately,
  on a server. The program reaches it over HTTPS.

With the SDK's jars in `sdk/` and its dependencies in `deps/`, a
Linux or macOS shell builds and runs it like this (on Windows, separate the
class path with `;`):

```sh
CP=sdk/syndeo-runtime-client-0.1.0-dev.jar:deps/jackson-databind-3.3.1.jar:deps/jackson-core-3.3.1.jar:deps/jackson-annotations-2.23.jar
javac --release 17 -Xlint:all -Werror -d classes -cp "$CP" src/example/Consumer.java
SYNDEO_BASE=https://runtime.example SYNDEO_CA=ca.pem SYNDEO_TOKEN=... \
  java -cp "classes:$CP" example.Consumer
```

`SYNDEO_CA` is needed only for a runtime whose certificate comes from a CA of
your own. Against a certificate that the JDK's own CAs vouch for, use
`RuntimeClient.create(base, token)`.

What it does, and prints a line for:
- creates a session twice with one idempotency key, and gets one session;
- has an agent navigate the mock's form, type into it, and verify the field;
- reads a frame from the agent's event stream;
- completes the session, and sees the stream end;
- deletes the session.

The mock is not a browser: its frames are labelled test cards. None of this
shows how a real web page behaves.
