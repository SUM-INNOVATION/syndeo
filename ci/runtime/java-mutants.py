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
and the run failed in exactly the way listed for it:
- Every JUnit failure it causes is listed: the intended one, and the related
  ones first seen in CI run 49693408743. Each is pinned by its test class and
  method, JUnit's whole assertion line, the test's source line in the trace
  (--check confirms that line still holds the assertion) and, where given, a
  "Caused by:" line, exactly.
- No other test may fail, and no listed failure may be missing or differ.
  JUnit's own count of failed tests must equal the failures read, and no
  container may fail.
- The harness must panic once, with the message listed.
A compile error, a hang, a run that passed, or a failure in any other way is
reported as not caught.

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

PKG = "com.sum.syndeo.runtime"
TESTS = "src/test/java/com/sum/syndeo/runtime"
AFE = "org.opentest4j.AssertionFailedError: "
# The harness's panic when JUnit reports a failure (java_client.rs).
JUNIT_FAILED = "the Java client's tests failed"


def fails(test, method, at, assertion, line, cause=None):
    """A JUnit failure a mutant must cause: in test class `test`, method
    `method`, at `test`.java line `at`, where the statement holds `assertion`.
    JUnit's line after "=> " is `line`, exactly; with `cause`, one of the
    failure's "Caused by:" lines is `cause`, exactly."""
    return {
        "class": f"{PKG}.{test}",
        "file": f"{TESTS}/{test}.java",
        "method": method,
        "at": at,
        "frame": f"{PKG}.{test}.{method}({test}.java:{at})",
        "assertion": assertion,
        "line": line,
        "cause": cause,
    }


# name, file under clients/java, text, replacement, and what must happen:
# - intended: the JUnit failure the mutant is for (None for the mutants that
#   keep tests from running, which the harness itself must catch);
# - related: every other JUnit failure it causes, first seen in CI run
#   49693408743; a mutant must cause exactly these and no others;
# - harness: the message of the harness's one panic (a string, or strings
#   that must all be in it);
# - why.

# A TLS mutant lets the handshake through, so the call reaches the runtime,
# which refuses the test's unused token. Any other ApiException (another
# operation, another refusal) is not this mutant being caught. The runtime
# never echoes a token, so this line is as near to "the unused token was
# refused" as an answer can say; the call carries no other token.
TLS_PASSED = AFE + "Unexpected exception type thrown, expected: <com.sum.syndeo.runtime.TransportException> but was: <com.sum.syndeo.runtime.ApiException>"
TOKEN_REFUSED = "com.sum.syndeo.runtime.ApiException: capabilities: unauthenticated: a valid bearer token is required"
ENDED_AS_REVOKED = (
    AFE + "Unexpected type, expected: <com.sum.syndeo.runtime.Model.StreamMessage.Ended> "
    "but was: <com.sum.syndeo.runtime.Model.StreamMessage.Revoked>"
)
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
        "intended": fails(
            "LiveTest", "otherAuthoritiesAreRefused", 266,
            "assertThrows(TransportException.class, c::capabilities)", TLS_PASSED, TOKEN_REFUSED,
        ),
        "related": [],
        "harness": JUNIT_FAILED,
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
        "intended": fails(
            "LiveTest", "theHostNameIsChecked", 275,
            'RuntimeClient.trusting(byName, "sya_unused", ca).capabilities()', TLS_PASSED, TOKEN_REFUSED,
        ),
        "related": [],
        "harness": JUNIT_FAILED,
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
        "intended": fails(
            "LiveTest", "aLostAnswerIsRetriedWithTheSameKey", 550,
            'assertEquals(1, labelled(label), "sent again with the same key, still one session")',
            AFE + "sent again with the same key, still one session ==> expected: <1> but was: <2>",
        ),
        "related": [
            # A call that is safe to send again reports no key; the mutant
            # gives it a fresh one.
            fails(
                "WireTest", "noAnswer", 251,
                "assertTrue(safe.idempotencyKey().isEmpty())",
                AFE + "expected: <true> but was: <false>",
            ),
        ],
        "harness": JUNIT_FAILED,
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
        "intended": fails(
            "LiveTest", "takeoverFencesTheAgent", 332,
            'ErrorCode.STALE_EPOCH, code(() -> agent.typeText(s, epoch, name.element(), "x", false, null))',
            AFE + "expected: <stale_epoch> but was: <not_controller>",
        ),
        "related": [],
        "harness": JUNIT_FAILED,
        "why": "typing is sent at the session's current epoch, read just before, rather than the "
        "epoch the caller acted on; an agent's input after a takeover must then be seen not "
        "refused as stale",
    },
    {
        "name": "revocation-unreported",
        "file": "src/main/java/com/sum/syndeo/runtime/Model.java",
        "old": '            case "revoked" -> new StreamMessage.Revoked(str(n, "reason"));\n',
        "new": '            case "revoked" -> new StreamMessage.Other(type);\n',
        "intended": fails(
            "LiveTest", "privateModeWithholdsThePage", 365,
            "next(agentSees, \"the agent's stream says it is revoked\"",
            AFE + "the agent's stream says it is revoked: no such event within 15 s",
        ),
        "related": [
            # Decoding a revocation, without a runtime.
            fails(
                "WireTest", "streamEvents", 148,
                'new StreamMessage.Revoked("private mode")',
                AFE + "expected: <Revoked[reason=private mode]> but was: <Other[type=revoked]>",
            ),
        ],
        "harness": JUNIT_FAILED,
        "why": "a stream's revocation reaches the caller as an unknown event; when a person goes "
        "private, the agent's stream must then be seen not saying it was revoked",
    },
    {
        "name": "completion-reported-revoked",
        "file": "src/main/java/com/sum/syndeo/runtime/Model.java",
        "old": '            case "ended" -> new StreamMessage.Ended();\n',
        "new": '            case "ended" -> new StreamMessage.Revoked("ended");\n',
        "intended": fails(
            "LiveTest", "completingEndsTheStreams", 521,
            'next(view, "the stream says it ended"',
            AFE + "the stream says it ended: no such event within 15 s",
        ),
        "related": [
            # A reader that falls behind must still get the end.
            fails(
                "StreamTest", "latestWins", 134,
                "assertInstanceOf(StreamMessage.Ended.class, got.get(10))",
                ENDED_AS_REVOKED,
            ),
            # Decoding an end, without a runtime.
            fails(
                "WireTest", "streamEvents", 147,
                "assertInstanceOf(StreamMessage.Ended.class, Model.streamMessage(",
                ENDED_AS_REVOKED,
            ),
        ],
        "harness": JUNIT_FAILED,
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
        "intended": None,
        "related": [],
        "harness": ("tests skipped", "left: 1", "right: 0"),
        "why": "a required live test is disabled, so JUnit skips it and still exits 0; the "
        "harness must refuse the skip",
    },
    {
        "name": "live-test-unannotated",
        "file": "src/test/java/com/sum/syndeo/runtime/LiveTest.java",
        "old": '    @Test\n    @DisplayName("cancelling a call or interrupting its thread',
        "new": '    @DisplayName("cancelling a call or interrupting its thread',
        "intended": None,
        "related": [],
        "harness": "LiveTest.java does not declare exactly the required live tests",
        "why": "a required live test loses its @Test, so it is neither run nor counted; the "
        "harness's list of required tests must notice",
    },
    {
        "name": "live-suite-not-selected",
        "file": "build.py",
        "old": "    if not live:\n",
        "new": "    if True:\n",
        "intended": None,
        "related": [],
        "harness": "the live tests that passed are not all those required",
        "why": "build.py leaves LiveTest out even with --live, so only the unit tests run and "
        "JUnit passes; the harness must notice that no live test ran",
    },
]


def names():
    return [m["name"] for m in MUTANTS]


def read(path):
    with open(path, encoding="utf-8") as f:
        return f.read()


def expected(m):
    """Every JUnit failure mutant `m` must cause: the intended one first."""
    return ([m["intended"]] if m["intended"] else []) + m["related"]


def statement(text, at):
    """The statement that starts on line `at` of `text`, its whitespace
    collapsed: lines up to one ending in ";" or "{" (at most six)."""
    lines = text.splitlines()[at - 1:at + 5]
    out = []
    for line in lines:
        out.append(line)
        if line.rstrip().endswith((";", "{")):
            break
    return " ".join(" ".join(out).split())


def check(repo):
    bad = 0
    for m in MUTANTS:
        n = read(os.path.join(repo, CLIENT, m["file"])).count(m["old"])
        if n != 1:
            print(f"java-mutants.py: {m['name']}: its text is in {m['file']} {n} times, not once")
            bad += 1
        if not m["harness"]:
            print(f"java-mutants.py: {m['name']}: no harness message")
            bad += 1
        for w in expected(m):
            if w["file"] == m["file"]:
                print(f"java-mutants.py: {m['name']} changes {w['file']}, whose line numbers it expects")
                bad += 1
            found = statement(read(os.path.join(repo, CLIENT, w["file"])), w["at"])
            if " ".join(w["assertion"].split()) not in found:
                print(
                    f"java-mutants.py: {m['name']}: {w['file']}:{w['at']} no longer holds "
                    f"{w['assertion']!r} (it holds {found[:160]!r})"
                )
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
    """JUnit's "Failures (N):" section: one dict per failed test, with its
    class, method, line (after "=> "), frames (its own trace) and causes
    (its "Caused by:" lines, without that prefix). A failed container has no
    method, and is counted by junit_counts instead."""
    out = []
    source = None
    current = None
    for line in text.splitlines():
        s = line.strip()
        m = re.search(r"MethodSource \[className = '([^']*)', methodName = '([^']*)'", line)
        if current is not None and (
            not s or "Source [" in s or s.startswith("JUnit ") or s.startswith("Test run finished")
        ):
            out.append(current)
            current = None
        if "Source [" in s:
            source = (m.group(1), m.group(2)) if m else None
            continue
        if current is not None:
            if s.startswith("Caused by: "):
                current["causes"].append(s[len("Caused by: "):])
            elif not current["causes"]:
                current["frames"].append(s)
        elif s.startswith("=> ") and source is not None:
            current = {"class": source[0], "method": source[1], "line": s[3:], "frames": [], "causes": []}
            source = None
    if current is not None:
        out.append(current)
    return out


def junit_counts(text):
    """(failed tests, failed containers), summed over JUnit's summaries."""
    tests = sum(int(n) for n in re.findall(r"\[\s*(\d+) tests failed\s*\]", text))
    containers = sum(int(n) for n in re.findall(r"\[\s*(\d+) containers failed\s*\]", text))
    return tests, containers


def matches(w, f):
    return (
        f["class"] == w["class"]
        and f["method"] == w["method"]
        and f["line"] == w["line"]
        and w["frame"] in f["frames"]
        and (w["cause"] is None or w["cause"] in f["causes"])
    )


def short(w):
    return f"{w['class'].rsplit('.', 1)[1]}.{w['method']}:{w['at']}"


def said(f):
    return f"{f['class'].rsplit('.', 1)[-1]}.{f['method']}: {f['line']}" + (
        f" (caused by {' / '.join(f['causes'])})" if f["causes"] else ""
    )


def says(text, message):
    """Whether `text` has `message`: one string, or every string of a tuple."""
    parts = (message,) if isinstance(message, str) else message
    return all(p in text for p in parts)


def verdict(m, code, text):
    """(verdict, detail) for one mutant's run."""
    if code is None:
        return "HUNG", f"no end within {RUN_LIMIT_S} s"
    if "build.py: the client does not compile cleanly" in text or "build.py: the tests do not compile cleanly" in text:
        return "NOT COMPILED", "javac refused it"
    if code == 0:
        return "SURVIVED", "the harness passed"
    problems = []
    seen = failures(text)
    left = list(seen)
    for w in expected(m):
        hit = next((f for f in left if matches(w, f)), None)
        if hit is None:
            problems.append(
                f"no failure of {short(w)} with \"{w['line']}\""
                + (f", caused by \"{w['cause']}\"" if w["cause"] else "")
            )
        else:
            left.remove(hit)
    for f in left:
        problems.append(f"unexpected failure: {said(f)}")
    tests, containers = junit_counts(text)
    if tests != len(seen):
        problems.append(f"JUnit counts {tests} failed tests, but {len(seen)} were read")
    if containers:
        problems.append(f"JUnit counts {containers} failed containers")
    blocks = panics(text)
    if len(blocks) != 1 or not says(blocks[0], m["harness"]):
        problems.append(
            f"the harness did not panic once with {m['harness']!r}: "
            + (" | ".join(" ".join(b.split())[:200] for b in blocks) or "no panic")
        )
    if "test result: FAILED. 0 passed; 1 failed" not in text:
        problems.append("the harness's test did not fail")
    if problems:
        return "FAILED OTHERWISE", "; ".join(problems)
    if m["intended"]:
        w = m["intended"]
        detail = f"{short(w)}: {w['line'][len(AFE):] if w['line'].startswith(AFE) else w['line']}"
        if w["cause"]:
            detail += f"; caused by {w['cause']}"
        if m["related"]:
            detail += "; and, as listed, " + ", ".join(short(r) for r in m["related"])
        return "caught as intended", detail
    return "caught as intended", " ".join(blocks[0].split())[:300] + "; no JUnit failure"


def baseline_passed(code, text):
    """(passed, why not) for the unchanged client's run."""
    if code is None:
        return False, f"no end within {RUN_LIMIT_S} s"
    problems = []
    if code != 0 or "test result: ok. 1 passed; 0 failed" not in text:
        problems.append("the harness did not pass")
    for f in failures(text):
        problems.append(f"failure: {said(f)}")
    if junit_counts(text) != (0, 0):
        problems.append("JUnit counts failures")
    if panics(text):
        problems.append("the harness panicked")
    return not problems, "; ".join(problems)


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
    baseline_ok, why = baseline_passed(code, text)
    print(f"java-mutants.py: baseline: {'passed' if baseline_ok else 'FAILED: ' + why} ({took:.0f} s)", flush=True)
    if not baseline_ok:
        rows.append(("baseline", "FAILED", f"the unchanged client did not pass ({why}); no mutant was run", took))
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
