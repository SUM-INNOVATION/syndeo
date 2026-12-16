#!/usr/bin/env python3
"""The Java client with one safeguard taken out, which its tests must catch.

    java-mutants.py names              each mutant's name, one a line
    java-mutants.py --check <repo>     each mutant's text is in <repo>'s source
                                       exactly once
    java-mutants.py run <repo> <out>   the baseline, then every mutant (CI)

`run` needs a JDK (JAVA_HOME; CI gives it the pinned Zulu 21) and runs
crates/syndeo-runtime/tests/java_client.rs, which starts the runtime with the
mock engine and runs the client's whole suite, unit and live, against it.

- First the baseline: an unchanged copy of clients/java, which must pass.
- Then each mutant, in a fresh copy of clients/java of its own, built into
  that copy's own build/ directory (SYNDEO_TEST_JAVA_CLIENT points the harness
  at it). Nothing in <repo> is changed.
- At the end, every file under clients/java (but build/) and the harness must
  be byte for byte what it was at the start, and git's view of them the
  same.

A mutant counts as caught only if it compiled, the run ended within its time,
and the run failed in the one way named for it: the named test failed with
the named message, or, for the mutants that keep tests from running, the
harness failed with the named message. A compile error, a hang, a run that
passed, or a failure in some other way is reported as not caught. Other
tests failing as well are recorded, not counted against it.

Each run's output is kept in <out>/<name>.log, and a table in
<out>/results.md (and the step summary, in CI). The command fails unless the
baseline passed, every mutant was caught as intended, and the source was put
back.

Standard library only.
"""

import hashlib
import os
import re
import shutil
import signal
import subprocess
import sys
import time

CLIENT = "clients/java"
HARNESS = "crates/syndeo-runtime/tests/java_client.rs"
TEST = "the_java_client_works_against_the_runtime"
RUN_LIMIT_S = 900

# name, file under clients/java, text, replacement, what catches it, and why.
# A catch is ("junit", test method, message) or ("harness", message); a
# message is a string, or a tuple of strings that must all appear.
MUTANTS = [
    {
        "name": "chain-unverified",
        "file": "src/main/java/com/sum/syndeo/runtime/Trust.java",
        "old": "            context.init(null, tmf.getTrustManagers(), null);\n",
        "new": (
            "            context.init(null, new javax.net.ssl.TrustManager[] {\n"
            "                new javax.net.ssl.X509TrustManager() {\n"
            "                    @Override\n"
            "                    public void checkClientTrusted(java.security.cert.X509Certificate[] c, String a) {}\n"
            "                    @Override\n"
            "                    public void checkServerTrusted(java.security.cert.X509Certificate[] c, String a) {}\n"
            "                    @Override\n"
            "                    public java.security.cert.X509Certificate[] getAcceptedIssuers() {\n"
            "                        return new java.security.cert.X509Certificate[0];\n"
            "                    }\n"
            "                }\n"
            "            }, null);\n"
        ),
        "catch": ("junit", "otherAuthoritiesAreRefused", ("Unexpected exception type thrown", "but was: <com.sum.syndeo.runtime.ApiException>")),
        "why": "a client trusting given CAs accepts any certificate chain. A runtime another CA "
        "vouches for must then be seen accepted: the handshake that should fail succeeds, and "
        "the runtime itself answers, refusing the test's unused token (ApiException), where a "
        "TransportException from the handshake is due",
    },
    {
        "name": "hostname-unchecked",
        "file": "src/main/java/com/sum/syndeo/runtime/Trust.java",
        "old": "            context.init(null, tmf.getTrustManagers(), null);\n",
        "new": (
            "            javax.net.ssl.X509TrustManager pkix = (javax.net.ssl.X509TrustManager) tmf.getTrustManagers()[0];\n"
            "            context.init(null, new javax.net.ssl.TrustManager[] {\n"
            "                new javax.net.ssl.X509ExtendedTrustManager() {\n"
            "                    @Override\n"
            "                    public void checkClientTrusted(java.security.cert.X509Certificate[] c, String a)\n"
            "                            throws java.security.cert.CertificateException {\n"
            "                        pkix.checkClientTrusted(c, a);\n"
            "                    }\n"
            "                    @Override\n"
            "                    public void checkServerTrusted(java.security.cert.X509Certificate[] c, String a)\n"
            "                            throws java.security.cert.CertificateException {\n"
            "                        pkix.checkServerTrusted(c, a);\n"
            "                    }\n"
            "                    @Override\n"
            "                    public void checkClientTrusted(\n"
            "                            java.security.cert.X509Certificate[] c, String a, java.net.Socket s)\n"
            "                            throws java.security.cert.CertificateException {\n"
            "                        pkix.checkClientTrusted(c, a);\n"
            "                    }\n"
            "                    @Override\n"
            "                    public void checkServerTrusted(\n"
            "                            java.security.cert.X509Certificate[] c, String a, java.net.Socket s)\n"
            "                            throws java.security.cert.CertificateException {\n"
            "                        pkix.checkServerTrusted(c, a);\n"
            "                    }\n"
            "                    @Override\n"
            "                    public void checkClientTrusted(\n"
            "                            java.security.cert.X509Certificate[] c, String a, javax.net.ssl.SSLEngine e)\n"
            "                            throws java.security.cert.CertificateException {\n"
            "                        pkix.checkClientTrusted(c, a);\n"
            "                    }\n"
            "                    @Override\n"
            "                    public void checkServerTrusted(\n"
            "                            java.security.cert.X509Certificate[] c, String a, javax.net.ssl.SSLEngine e)\n"
            "                            throws java.security.cert.CertificateException {\n"
            "                        pkix.checkServerTrusted(c, a);\n"
            "                    }\n"
            "                    @Override\n"
            "                    public java.security.cert.X509Certificate[] getAcceptedIssuers() {\n"
            "                        return pkix.getAcceptedIssuers();\n"
            "                    }\n"
            "                }\n"
            "            }, null);\n"
        ),
        "catch": ("junit", "theHostNameIsChecked", ("Unexpected exception type thrown", "but was: <com.sum.syndeo.runtime.ApiException>")),
        "why": "the chain is still verified, by the same PKIX trust manager, but through calls "
        "that carry no connection, so no host name is checked. A name the certificate does not "
        "carry must then be seen accepted: the runtime answers (ApiException, the unused token "
        "refused) where the handshake should have failed",
    },
    {
        "name": "fresh-key-after-loss",
        "file": "src/main/java/com/sum/syndeo/runtime/RuntimeClient.java",
        "old": "            throw noAnswer(op, p.key(), e);\n",
        "new": "            throw noAnswer(op, newIdempotencyKey(), e);\n",
        "catch": (
            "junit",
            "aLostAnswerIsRetriedWithTheSameKey",
            "sent again with the same key, still one session",
        ),
        "why": "when an answer is lost, the key reported to send again with is a fresh one, "
        "not the one the request carried; sending again must then be seen making a second session",
    },
    {
        "name": "stale-epoch-refreshed",
        "file": "src/main/java/com/sum/syndeo/runtime/RuntimeClient.java",
        "old": (
            "    public ActionResult typeText(String session, long epoch, String element, String text, "
            "boolean replace, String key) {\n"
            "        ObjectNode b = Json.object();\n"
            "        b.put(\"epoch\", epoch);\n"
        ),
        "new": (
            "    public ActionResult typeText(String session, long epoch, String element, String text, "
            "boolean replace, String key) {\n"
            "        ObjectNode b = Json.object();\n"
            "        b.put(\"epoch\", getSession(session).control().epoch());\n"
        ),
        "catch": ("junit", "takeoverFencesTheAgent", "expected: <stale_epoch> but was:"),
        "why": "typing is sent at the session's current epoch, read just before, rather than the "
        "epoch the caller acted on; an agent's input after a takeover must then be seen not "
        "refused as stale",
    },
    {
        "name": "revocation-unreported",
        "file": "src/main/java/com/sum/syndeo/runtime/Model.java",
        "old": '            case "revoked" -> new StreamMessage.Revoked(str(n, "reason"));\n',
        "new": '            case "revoked" -> new StreamMessage.Other(type);\n',
        "catch": (
            "junit",
            "privateModeWithholdsThePage",
            "the agent's stream says it is revoked: no such event",
        ),
        "why": "a stream's revocation reaches the caller as an unknown event; when a person goes "
        "private, the agent's stream must then be seen not saying it was revoked",
    },
    {
        "name": "completion-reported-revoked",
        "file": "src/main/java/com/sum/syndeo/runtime/Model.java",
        "old": '            case "ended" -> new StreamMessage.Ended();\n',
        "new": '            case "ended" -> new StreamMessage.Revoked("ended");\n',
        "catch": ("junit", "completingEndsTheStreams", "the stream says it ended: no such event"),
        "why": "a stream that ended because its session completed is reported as revoked; the "
        "stream of a completed session must then be seen not saying it ended",
    },
    {
        "name": "live-test-disabled",
        "file": "src/test/java/com/sum/syndeo/runtime/LiveTest.java",
        "old": '    @Test\n    @DisplayName("the mock says it is the mock, and unsandboxed")\n',
        "new": (
            "    @Test\n"
            "    @org.junit.jupiter.api.Disabled\n"
            '    @DisplayName("the mock says it is the mock, and unsandboxed")\n'
        ),
        "catch": ("harness", "tests skipped"),
        "why": "a required live test is disabled, so JUnit skips it and still exits 0; the "
        "harness must refuse the skip",
    },
    {
        "name": "live-test-unannotated",
        "file": "src/test/java/com/sum/syndeo/runtime/LiveTest.java",
        "old": '    @Test\n    @DisplayName("cancelling a call or interrupting its thread',
        "new": '    @DisplayName("cancelling a call or interrupting its thread',
        "catch": ("harness", "LiveTest.java does not declare exactly the required live tests"),
        "why": "a required live test loses its @Test, so it is neither run nor counted; the "
        "harness's list of required tests must notice",
    },
    {
        "name": "live-suite-not-selected",
        "file": "build.py",
        "old": "    if not live:\n",
        "new": "    if True:\n",
        "catch": ("harness", "the live tests that passed are not all those required"),
        "why": "build.py leaves LiveTest out even with --live, so only the unit tests run and "
        "JUnit passes; the harness must notice that no live test ran",
    },
]


def names():
    return [m["name"] for m in MUTANTS]


def read(path):
    with open(path, encoding="utf-8") as f:
        return f.read()


def check(repo):
    bad = 0
    for m in MUTANTS:
        n = read(os.path.join(repo, CLIENT, m["file"])).count(m["old"])
        if n != 1:
            print(f"java-mutants.py: {m['name']}: its text is in {m['file']} {n} times, not once")
            bad += 1
    if len(set(names())) != len(MUTANTS):
        print("java-mutants.py: two mutants share a name")
        bad += 1
    return bad == 0


def snapshot(repo):
    """SHA-256 of every file the runs read: clients/java but build/, and the harness."""
    out = {}
    top = os.path.join(repo, CLIENT)
    for root, dirs, files in os.walk(top):
        if os.path.abspath(root) == os.path.abspath(top):
            dirs[:] = [d for d in dirs if d != "build"]
        for f in files:
            path = os.path.join(root, f)
            with open(path, "rb") as fh:
                out[os.path.relpath(path, repo)] = hashlib.sha256(fh.read()).hexdigest()
    with open(os.path.join(repo, HARNESS), "rb") as fh:
        out[HARNESS] = hashlib.sha256(fh.read()).hexdigest()
    return out


def git_status(repo):
    """git's view of what the runs read (not of <out>, which may be in the repository)."""
    r = subprocess.run(
        ["git", "-C", repo, "status", "--porcelain", "--untracked-files=all", "--", CLIENT, HARNESS],
        capture_output=True,
        text=True,
        check=True,
    )
    return r.stdout


def copy_client(repo, into):
    """clients/java without build/, plus its checked libraries (build/lib)."""
    src = os.path.join(repo, CLIENT)
    dst = os.path.join(into, "java")
    shutil.copytree(src, dst, ignore=shutil.ignore_patterns("build"))
    lib = os.path.join(src, "build", "lib")
    if os.path.isdir(lib):
        shutil.copytree(lib, os.path.join(dst, "build", "lib"))
    return dst


def apply(m, client):
    path = os.path.join(client, m["file"])
    text = read(path)
    if text.count(m["old"]) != 1:
        raise SystemExit(f"java-mutants.py: {m['name']} does not apply")
    with open(path, "w", encoding="utf-8") as f:
        f.write(text.replace(m["old"], m["new"]))


def harness(repo, client, log):
    """Run the harness on `client`; (exit code or None if it ran out of time, output)."""
    env = dict(os.environ)
    env["SYNDEO_TEST_JAVA_HOMES"] = os.environ["JAVA_HOME"]
    env["SYNDEO_TEST_JAVA_CLIENT"] = client
    cmd = [
        "cargo", "test", "-p", "syndeo-runtime", "--test", "java_client", "--locked",
        "--", "--ignored", "--exact", TEST, "--nocapture",
    ]
    with open(log, "w", encoding="utf-8") as out:
        p = subprocess.Popen(
            cmd, cwd=repo, env=env, stdout=out, stderr=subprocess.STDOUT, start_new_session=True
        )
        try:
            code = p.wait(timeout=RUN_LIMIT_S)
        except subprocess.TimeoutExpired:
            os.killpg(p.pid, signal.SIGKILL)
            p.wait()
            code = None
    return code, read(log)


def failures(text):
    """JUnit's "Failures (N):" section: (test method, the line after =>), one per failure."""
    out = []
    method = None
    for line in text.splitlines():
        m = re.search(r"methodName = '([^']*)'", line)
        if m:
            method = m.group(1)
            continue
        s = line.strip()
        if s.startswith("=> ") and method is not None:
            out.append((method, s[3:]))
            method = None
    return out


def verdict(m, code, text):
    """(verdict, detail) for one mutant's run."""
    if code is None:
        return "HUNG", f"no end within {RUN_LIMIT_S} s"
    if "build.py: the client does not compile cleanly" in text or "build.py: the tests do not compile cleanly" in text:
        return "NOT COMPILED", "javac refused it"
    if code == 0:
        return "SURVIVED", "the harness passed"
    found = failures(text)
    others = sorted({t for t, _ in found})
    kind = m["catch"][0]
    if kind == "junit":
        _, test, message = m["catch"]
        hits = [msg for t, msg in found if t == test and says(msg, message)]
        if hits:
            extra = [t for t in others if t != test]
            return "caught as intended", f"{test}: {hits[0]}" + (
                f"; also failed: {', '.join(extra)}" if extra else ""
            )
        return "FAILED OTHERWISE", (
            f"{test} did not fail with \"{message}\"; failed: {', '.join(others) or 'no JUnit test'}"
        )
    _, message = m["catch"]
    blocks = panics(text)
    hit = next((b for b in blocks if says(b, message)), None)
    if hit is not None and "test result: FAILED. 0 passed; 1 failed" in text:
        first = " ".join(hit.split())
        return "caught as intended", first[:300] + (f"; JUnit failures: {', '.join(others)}" if others else "")
    return "FAILED OTHERWISE", (
        f"the harness did not fail with \"{message}\": "
        + (" | ".join(" ".join(b.split())[:200] for b in blocks) or "no panic")
    )


def says(text, message):
    """Whether `text` has `message`: one string, or every string of a tuple."""
    parts = (message,) if isinstance(message, str) else message
    return all(p in text for p in parts)


def panics(text):
    """Each panic's message: the lines after "panicked at", up to a blank line or "note:"."""
    out = []
    lines = text.splitlines()
    for i, line in enumerate(lines):
        if "panicked at" not in line:
            continue
        body = []
        for follow in lines[i + 1:]:
            if not follow.strip() or follow.startswith("note:") or follow.startswith("stack backtrace:"):
                break
            body.append(follow)
        out.append("\n".join(body))
    return out


def run(repo, out):
    repo = os.path.abspath(repo)
    out = os.path.abspath(out)
    os.makedirs(out, exist_ok=True)
    if "JAVA_HOME" not in os.environ:
        raise SystemExit("java-mutants.py: set JAVA_HOME to the JDK to run with")
    if not check(repo):
        raise SystemExit("java-mutants.py: a mutant no longer applies")
    before = snapshot(repo)
    status_before = git_status(repo)
    work = os.path.join(out, "work")
    shutil.rmtree(work, ignore_errors=True)

    rows = []
    t = time.monotonic()
    base = copy_client(repo, os.path.join(work, "baseline"))
    code, text = harness(repo, base, os.path.join(out, "baseline.log"))
    took = time.monotonic() - t
    baseline_ok = code == 0 and "test result: ok. 1 passed; 0 failed" in text
    print(f"java-mutants.py: baseline: {'passed' if baseline_ok else 'FAILED'} ({took:.0f} s)", flush=True)
    if not baseline_ok:
        rows.append(("baseline", "FAILED", "the unchanged client did not pass; no mutant was run", took))
    else:
        rows.append(("baseline", "passed", "the unchanged client passed", took))
        for m in MUTANTS:
            t = time.monotonic()
            client = copy_client(repo, os.path.join(work, m["name"]))
            apply(m, client)
            code, text = harness(repo, client, os.path.join(out, m["name"] + ".log"))
            v, detail = verdict(m, code, text)
            took = time.monotonic() - t
            rows.append((m["name"], v, detail, took))
            print(f"java-mutants.py: {m['name']}: {v}: {detail} ({took:.0f} s)", flush=True)
            shutil.rmtree(client, ignore_errors=True)

    after = snapshot(repo)
    status_after = git_status(repo)
    restored = before == after and status_before == status_after
    changed = sorted(k for k in set(before) | set(after) if before.get(k) != after.get(k))
    rows.append((
        "source put back",
        "yes" if restored else "NO",
        f"{len(before)} files byte for byte as before, and git's status the same"
        if restored
        else f"changed: {', '.join(changed) or 'git status differs'}",
        0.0,
    ))

    lines = [
        "| run | verdict | detail | seconds |",
        "|---|---|---|---|",
    ]
    for name, v, detail, took in rows:
        lines.append(f"| {name} | {v} | {detail.replace('|', '/')} | {took:.0f} |")
    table = "\n".join(lines) + "\n"
    with open(os.path.join(out, "results.md"), "w", encoding="utf-8") as f:
        f.write(table)
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a", encoding="utf-8") as f:
            f.write("### Java mutants (JDK at " + os.environ["JAVA_HOME"] + ")\n\n" + table)
    print(table)
    shutil.rmtree(work, ignore_errors=True)

    caught = sum(1 for _, v, _, _ in rows if v == "caught as intended")
    ok = baseline_ok and restored and caught == len(MUTANTS)
    print(f"java-mutants.py: {caught} of {len(MUTANTS)} caught as intended; "
          f"baseline {'passed' if baseline_ok else 'FAILED'}; source {'put back' if restored else 'NOT put back'}")
    return ok


def main(argv):
    if argv == ["names"]:
        print("\n".join(names()))
        return 0
    if len(argv) == 2 and argv[0] == "--check":
        return 0 if check(argv[1]) else 1
    if len(argv) == 3 and argv[0] == "run":
        return 0 if run(argv[1], argv[2]) else 1
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
