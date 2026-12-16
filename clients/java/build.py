"""Test the runtime's Java client with the JDK's own tools: CI's driver.

    python3 -I clients/java/build.py fetch          # libraries, checked against deps.lock
    python3 -I clients/java/build.py jdk 21         # a pinned JDK for this machine; prints its home
    JAVA_HOME=... python3 -I clients/java/build.py test [--live]

This is internal: CI and developers run the tests with it. Building and using
the SDK needs no Python: BuildSdk.java builds its jars with the JDK alone
(README.md).

No build tool: javac, jar's class path and JUnit's console launcher. Maven
and Gradle both run on Google's Guice and Guava (and Gradle on Kotlin), which
docs/dependency-policy.md keeps out. Every file fetched is checked against its
SHA-256 in deps.lock before it is used; a mismatch is an error, not a warning.

`test` compiles the client and its tests for Java 17 (--release 17) with
every lint warning an error, then runs the unit tests. With --live it also
runs LiveTest, which needs a runtime (crates/syndeo-runtime/tests/
java_client.rs starts one and sets SYNDEO_TEST_*); LiveTest fails, never
skips, without one.

JUnit runs with the JVM logging every class it loads. Afterwards this prints
how many of the classes in JUnit's jar that were compiled from Kotlin were
loaded, and how many of Kotlin's own (kotlin.*, kotlinx.*), as one line that
java_client.rs reads:

    build.py: class-loading kotlin_compiled_in_junit=10 kotlin_compiled_loaded=0 ...

Standard library only.
"""

import hashlib
import os
import platform
import re
import shutil
import struct
import subprocess
import sys
import tarfile
import urllib.request
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
BUILD = os.path.join(HERE, "build")
LIB = os.path.join(BUILD, "lib")
PACKAGE = "com.sum.syndeo.runtime"
RELEASE = "17"


def lock():
    """deps.lock as (role, file, sha256, url) rows."""
    rows = []
    with open(os.path.join(HERE, "deps.lock")) as f:
        for line in f:
            line = line.strip()
            if not line or line.startswith("#"):
                continue
            role, name, digest, url = line.split()
            if not url.startswith("https://"):
                sys.exit(f"build.py: {name} is not fetched over https")
            rows.append((role, name, digest, url))
    return rows


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def fetched(name, digest, url, into):
    """`url` as `into/name`, once its SHA-256 is `digest`."""
    os.makedirs(into, exist_ok=True)
    path = os.path.join(into, name)
    if os.path.exists(path) and sha256(path) == digest:
        return path
    part = path + ".part"
    with urllib.request.urlopen(url, timeout=120) as r, open(part, "wb") as out:
        shutil.copyfileobj(r, out)
    got = sha256(part)
    if got != digest:
        os.remove(part)
        sys.exit(f"build.py: {name} has SHA-256 {got}, not {digest} as deps.lock pins")
    os.replace(part, path)
    print(f"build.py: {name} fetched and checked", file=sys.stderr)
    return path


def fetch():
    for role, name, digest, url in lock():
        if role in ("sdk", "test"):
            fetched(name, digest, url, LIB)


def jars(role):
    return [os.path.join(LIB, name) for r, name, _, _ in lock() if r == role]


def this_machine():
    system = platform.system().lower()
    machine = platform.machine().lower()
    machine = {"arm64": "aarch64", "amd64": "x86_64"}.get(machine, machine)
    return f"{system}-{machine}"


def jdk(version):
    role = f"jdk-{version}-{this_machine()}"
    rows = [r for r in lock() if r[0] == role]
    if not rows:
        sys.exit(f"build.py: deps.lock pins no {role}")
    _, name, digest, url = rows[0]
    archive = fetched(name, digest, url, os.path.join(BUILD, "downloads"))
    home_parent = os.path.join(BUILD, f"jdk-{version}")
    top = name[: -len(".tar.gz")]
    home = os.path.join(home_parent, top)
    if not os.path.isdir(home):
        if not hasattr(tarfile, "data_filter"):
            sys.exit("build.py: this Python cannot unpack an archive safely (no tarfile data filter)")
        shutil.rmtree(home_parent, ignore_errors=True)
        with tarfile.open(archive) as t:
            t.extractall(home_parent, filter="data")
    if not os.path.isfile(os.path.join(home, "bin", "javac")):
        sys.exit(f"build.py: no bin/javac in {home}")
    print(home)


def class_facts(data):
    """A class file's UTF-8 constants and its SourceFile, if any."""
    pos = 8
    (count,) = struct.unpack(">H", data[pos:pos + 2])
    pos += 2
    pool = [None] * count
    i = 1
    while i < count:
        tag = data[pos]
        pos += 1
        if tag == 1:
            (n,) = struct.unpack(">H", data[pos:pos + 2])
            pool[i] = data[pos + 2:pos + 2 + n].decode("utf-8", "replace")
            pos += 2 + n
        elif tag in (3, 4, 9, 10, 11, 12, 17, 18):
            pos += 4
        elif tag in (5, 6):
            pos += 8
            i += 1
        elif tag in (7, 8, 16, 19, 20):
            pos += 2
        elif tag == 15:
            pos += 3
        else:
            raise ValueError(f"constant pool tag {tag}")
        i += 1
    pos += 6
    (n,) = struct.unpack(">H", data[pos:pos + 2])
    pos += 2 + 2 * n
    for _ in range(2):  # fields, then methods
        (n,) = struct.unpack(">H", data[pos:pos + 2])
        pos += 2
        for _ in range(n):
            (attrs,) = struct.unpack(">H", data[pos + 6:pos + 8])
            pos += 8
            for _ in range(attrs):
                (length,) = struct.unpack(">I", data[pos + 2:pos + 6])
                pos += 6 + length
    (n,) = struct.unpack(">H", data[pos:pos + 2])
    pos += 2
    source = None
    for _ in range(n):
        name, length = struct.unpack(">HI", data[pos:pos + 6])
        if pool[name] == "SourceFile":
            source = pool[struct.unpack(">H", data[pos + 6:pos + 8])[0]]
        pos += 6 + length
    return [s for s in pool if s is not None], source


def kotlin_compiled(jar):
    """The classes in `jar` compiled from Kotlin: a .kt SourceFile, or
    Kotlin's metadata annotation."""
    out = []
    with zipfile.ZipFile(jar) as z:
        for entry in z.namelist():
            if not entry.endswith(".class") or entry.startswith("META-INF/"):
                continue
            strings, source = class_facts(z.read(entry))
            if (source or "").endswith(".kt") or "Lkotlin/Metadata;" in strings:
                out.append(entry[: -len(".class")].replace("/", "."))
    return sorted(out)


LOADED = re.compile(r"\[class,load\]\s+(\S+)\s+source:\s*(.*)$")


def class_loading(log, junit):
    """What the class-loading log says of Kotlin, printed; the JVM rotates
    its log files, so every part is read."""
    loaded = {}
    parts = [log] + [f"{log}.{i}" for i in range(10)]
    for part in parts:
        if not os.path.exists(part):
            continue
        with open(part, encoding="utf-8", errors="replace") as f:
            for line in f:
                m = LOADED.search(line)
                if m:
                    loaded[m.group(1)] = m.group(2)
    jar = os.path.basename(junit)
    from_junit = sorted(n for n, source in loaded.items() if jar in source)
    compiled = kotlin_compiled(junit)
    compiled_loaded = sorted(set(compiled) & set(loaded))
    stdlib_loaded = sorted(n for n in loaded if n.startswith(("kotlin.", "kotlinx.")))
    looking = [n for n in from_junit if "Kotlin" in n]
    print(
        "build.py: class-loading"
        f" kotlin_compiled_in_junit={len(compiled)}"
        f" kotlin_compiled_loaded={len(compiled_loaded)}"
        f" kotlin_stdlib_loaded={len(stdlib_loaded)}"
        f" junit_loaded={len(from_junit)}"
        f" total_loaded={len(loaded)}",
        flush=True,
    )
    print(f"build.py: Kotlin-compiled classes in {jar}: {', '.join(compiled) or 'none'}")
    print(f"build.py: JUnit's own Java classes that look for Kotlin, loaded: {', '.join(looking) or 'none'}")
    for n in compiled_loaded + stdlib_loaded:
        print(f"build.py: LOADED {n} from {loaded[n]}")
    print(f"build.py: the JVM's class-loading log: {log}", flush=True)


def run(cmd, **kw):
    print("+ " + " ".join(cmd), file=sys.stderr, flush=True)
    return subprocess.run(cmd, **kw)


def sources(tree):
    out = []
    for root, _, files in os.walk(os.path.join(HERE, "src", tree, "java")):
        out += [os.path.join(root, f) for f in files if f.endswith(".java")]
    return sorted(out)


def test(live):
    home = os.environ.get("JAVA_HOME")
    if not home or not os.path.isfile(os.path.join(home, "bin", "javac")):
        sys.exit("build.py: set JAVA_HOME to a JDK")
    java = os.path.join(home, "bin", "java")
    javac = os.path.join(home, "bin", "javac")
    release = os.path.join(home, "release")
    if os.path.exists(release):
        with open(release) as f:
            facts = dict(
                line.strip().split("=", 1) for line in f if "=" in line and not line.startswith("#")
            )
        print(
            "build.py: JDK {} {} at {}".format(
                facts.get("IMPLEMENTOR", "?").strip('"'),
                facts.get("JAVA_RUNTIME_VERSION", facts.get("JAVA_VERSION", "?")).strip('"'),
                home,
            ),
            flush=True,
        )
    fetch()
    lib = jars("sdk")
    junit = jars("test")
    out = os.path.join(BUILD, "out-" + os.path.basename(os.path.normpath(home)))
    shutil.rmtree(out, ignore_errors=True)
    main_out = os.path.join(out, "main")
    test_out = os.path.join(out, "test")
    common = ["--release", RELEASE, "-encoding", "UTF-8", "-proc:none"]
    # The client: every lint an error (serial excepted: exceptions are not
    # meant to be serialized).
    r = run([javac, *common, "-Xlint:all,-serial", "-Werror", "-d", main_out,
             "-cp", os.pathsep.join(lib), *sources("main")])
    if r.returncode:
        sys.exit("build.py: the client does not compile cleanly")
    # The tests: the same.
    r = run([javac, *common, "-Xlint:all,-serial", "-Werror", "-d", test_out,
             "-cp", os.pathsep.join([main_out, *lib, *junit]), *sources("test")])
    if r.returncode:
        sys.exit("build.py: the tests do not compile cleanly")
    classes = [
        PACKAGE + "." + os.path.basename(p)[: -len(".java")]
        for p in sources("test")
        if p.endswith("Test.java")
    ]
    if not live:
        classes = [c for c in classes if not c.endswith(".LiveTest")]
    log = os.path.join(out, "class-load.log")
    cmd = [java, f"-Xlog:class+load=info:file={log}", "-jar", junit[0], "execute",
           "--class-path", os.pathsep.join([main_out, test_out, *lib]),
           "--fail-if-no-tests", "--disable-banner", "--disable-ansi-colors",
           "--details", "tree", "--details-theme", "ascii"]
    for c in classes:
        cmd += ["--select-class", c]
    r = run(cmd)
    class_loading(log, junit[0])
    sys.exit(r.returncode)


def main():
    args = sys.argv[1:]
    if args == ["fetch"]:
        fetch()
    elif len(args) == 2 and args[0] == "jdk":
        jdk(args[1])
    elif args and args[0] == "test" and set(args[1:]) <= {"--live"}:
        test("--live" in args[1:])
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
