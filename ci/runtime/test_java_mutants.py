#!/usr/bin/env python3
"""Regression tests for java-mutants.py's matcher: what it counts as a mutant
caught as intended, and what it does not.

    python3 -I -B ci/runtime/test_java_mutants.py

Standard library only: no JDK, runtime or network. The texts follow the
harness's real output: JUnit's tree report and summary, then the harness's
panic and libtest's result. Two are copied from CI run 49693408743.
"""

import importlib.util
import os
import shutil
import sys
import tempfile
import unittest

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
_spec = importlib.util.spec_from_file_location("java_mutants", os.path.join(HERE, "java-mutants.py"))
jm = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(jm)
M = {m["name"]: m for m in jm.MUTANTS}

PKG = "com.sum.syndeo.runtime"
HOME = "/home/runner/work/syndeo/syndeo/clients/java/build/jdk-21/zulu21.54.201-ca-jdk21.0.13.1-linux_aarch64"
TESTS_FAILED = f"{HOME}: the Java client's tests failed"
CAUGHT = "caught as intended"
NOT = "FAILED OTHERWISE"


def failure(cls, method, line, frames, causes=()):
    """One failed test, as JUnit's "Failures (N):" section shows it."""
    out = [
        f"  JUnit Jupiter:against the runtime:{method}",
        f"    MethodSource [className = '{PKG}.{cls}', methodName = '{method}', methodParameterTypes = '']",
        f"    => {line}",
    ]
    out += [f"       {f}" for f in frames]
    for c in causes:
        out += [
            f"     Caused by: {c}",
            f"       {PKG}.RuntimeClient.apiError(RuntimeClient.java:405)",
            "       [...]",
        ]
    return "\n".join(out)


def failure_of(w):
    """The failure expectation `w` describes, as JUnit would show it."""
    cls = w["class"].rsplit(".", 1)[1]
    return failure(
        cls,
        w["method"],
        w["line"],
        ["org.junit.jupiter.api.Assertions.assertEquals(Assertions.java:705)", w["frame"]],
        [w["cause"]] if w["cause"] else (),
    )


def junit(failures=(), tests=33, skipped=0, failed=None, containers_failed=0):
    """JUnit's report: the failures, then its summary. `failed` defaults to
    the number of failures shown."""
    failed = len(failures) if failed is None else failed
    lines = ["Thanks for using JUnit! Support its development at https://junit.org/sponsoring", ""]
    if failures:
        lines.append(f"Failures ({len(failures)}):")
        lines.extend(failures)
        lines.append("")
    lines.append("Test run finished after 16696 ms")
    for n, what in [
        (6, "containers found"), (0, "containers skipped"), (0, "containers aborted"),
        (6 - containers_failed, "containers successful"), (containers_failed, "containers failed"),
        (tests, "tests found"), (skipped, "tests skipped"), (0, "tests aborted"),
        (tests - skipped - failed, "tests successful"), (failed, "tests failed"),
    ]:
        lines.append(f"[{n:>10} {what:<20}]")
    return "\n".join(lines) + "\n"


def harness(report="", panics=(), passed=False):
    """libtest's output around a report: each panic, then the result line."""
    text = "running 1 test\n" + report
    for i, p in enumerate(panics):
        text += (
            f"\nthread 'the_java_client_works_against_the_runtime' ({4773 + i}) panicked at "
            f"crates/syndeo-runtime/tests/java_client.rs:209:9:\n{p}\nstack backtrace:\n"
            "   0: __rustc::rust_begin_unwind\n"
            "note: Some details are omitted, run with `RUST_BACKTRACE=full` for a verbose backtrace.\n"
        )
    if passed:
        return text + (
            "test the_java_client_works_against_the_runtime ... ok\n\n"
            "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 20.34s\n"
        )
    return text + (
        "test the_java_client_works_against_the_runtime ... FAILED\n\nfailures:\n\nfailures:\n"
        "    the_java_client_works_against_the_runtime\n\n"
        "test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 2 filtered out; finished in 20.45s\n"
    )


def as_listed(m):
    """The run mutant `m` is listed to cause."""
    if m["intended"] is None:
        raise ValueError(m["name"])
    return harness(junit([failure_of(w) for w in jm.expected(m)]), [TESTS_FAILED])


# Copied from CI run 49693408743 (the java-mutants artifact).
REAL_TLS = """\
Failures (1):
  JUnit Jupiter:against the runtime:a server another CA vouches for is refused, and so is one the JDK's CAs do not
    MethodSource [className = 'com.sum.syndeo.runtime.LiveTest', methodName = 'otherAuthoritiesAreRefused', methodParameterTypes = '']
    => org.opentest4j.AssertionFailedError: Unexpected exception type thrown, expected: <com.sum.syndeo.runtime.TransportException> but was: <com.sum.syndeo.runtime.ApiException>
       org.junit.jupiter.api.Assertions.assertThrows(Assertions.java:3234)
       com.sum.syndeo.runtime.LiveTest.otherAuthoritiesAreRefused(LiveTest.java:266)
     Caused by: com.sum.syndeo.runtime.ApiException: capabilities: unauthenticated: a valid bearer token is required
       com.sum.syndeo.runtime.RuntimeClient.apiError(RuntimeClient.java:405)
       com.sum.syndeo.runtime.RuntimeClient.answer(RuntimeClient.java:379)
       com.sum.syndeo.runtime.RuntimeClient.exchange(RuntimeClient.java:284)
       com.sum.syndeo.runtime.RuntimeClient.plain(RuntimeClient.java:438)
       com.sum.syndeo.runtime.RuntimeClient.capabilities(RuntimeClient.java:445)
       [...]

Test run finished after 16696 ms
[         6 containers found      ]
[         0 containers skipped    ]
[         0 containers aborted    ]
[         6 containers successful ]
[         0 containers failed     ]
[        33 tests found           ]
[         0 tests skipped         ]
[         0 tests aborted         ]
[        32 tests successful      ]
[         1 tests failed          ]
"""

REAL_FRESH_KEY = """\
Failures (2):
  JUnit Jupiter:against the runtime:an answer lost on the way back: sent again with the same key, the runtime made one session
    MethodSource [className = 'com.sum.syndeo.runtime.LiveTest', methodName = 'aLostAnswerIsRetriedWithTheSameKey', methodParameterTypes = '']
    => org.opentest4j.AssertionFailedError: sent again with the same key, still one session ==> expected: <1> but was: <2>
       org.junit.jupiter.api.Assertions.assertEquals(Assertions.java:705)
       com.sum.syndeo.runtime.LiveTest.aLostAnswerIsRetriedWithTheSameKey(LiveTest.java:550)
  JUnit Jupiter:bodies, answers and errors, without a runtime:no answer: a consequential call says which key to send again with
    MethodSource [className = 'com.sum.syndeo.runtime.WireTest', methodName = 'noAnswer', methodParameterTypes = '']
    => org.opentest4j.AssertionFailedError: expected: <true> but was: <false>
       org.junit.jupiter.api.Assertions.assertTrue(Assertions.java:190)
       com.sum.syndeo.runtime.WireTest.noAnswer(WireTest.java:251)

Test run finished after 16412 ms
[         6 containers found      ]
[         0 containers skipped    ]
[         0 containers aborted    ]
[         6 containers successful ]
[         0 containers failed     ]
[        33 tests found           ]
[         0 tests skipped         ]
[         0 tests aborted         ]
[        31 tests successful      ]
[         2 tests failed          ]
"""

TLS_LINE = jm.TLS_PASSED
TLS_FRAME = f"{PKG}.LiveTest.otherAuthoritiesAreRefused(LiveTest.java:266)"


def tls(causes, frame=TLS_FRAME):
    return failure(
        "LiveTest", "otherAuthoritiesAreRefused", TLS_LINE,
        ["org.junit.jupiter.api.Assertions.assertThrows(Assertions.java:3234)", frame], causes,
    )


class Caught(unittest.TestCase):
    def test_each_mutant_caught_when_it_fails_as_listed(self):
        for m in jm.MUTANTS:
            with self.subTest(m["name"]):
                if m["intended"] is not None:
                    text = as_listed(m)
                elif m["name"] == "live-test-disabled":
                    text = harness(
                        junit(skipped=1),
                        [f"assertion `left == right` failed: {HOME}: tests skipped\n  left: 1\n right: 0"],
                    )
                elif m["name"] == "live-test-unannotated":
                    text = harness("", [
                        "assertion `left == right` failed: LiveTest.java does not declare exactly the "
                        'required live tests\n  left: {"aDroppedViewDisconnectsItsHolder"}\n'
                        ' right: {"aDroppedViewDisconnectsItsHolder", "cancellationLetsGo"}'
                    ])
                else:
                    text = harness(junit(tests=19), [
                        f"assertion `left == right` failed: {HOME}: the live tests that passed are not "
                        'all those required\n  left: {}\n right: {"aDroppedViewDisconnectsItsHolder"}'
                    ])
                self.assertEqual(jm.verdict(m, 101, text)[0], CAUGHT, jm.verdict(m, 101, text)[1])

    def test_real_tls_report(self):
        v, detail = jm.verdict(M["chain-unverified"], 101, harness(REAL_TLS, [TESTS_FAILED]))
        self.assertEqual(v, CAUGHT, detail)
        self.assertIn("unauthenticated: a valid bearer token is required", detail)

    def test_real_report_with_its_related_failure(self):
        v, detail = jm.verdict(M["fresh-key-after-loss"], 101, harness(REAL_FRESH_KEY, [TESTS_FAILED]))
        self.assertEqual(v, CAUGHT, detail)
        self.assertIn("WireTest.noAnswer:251", detail)

    def test_every_listed_frame_is_where_the_assertion_is(self):
        # The line numbers above are this repository's; check() says so too.
        self.assertTrue(jm.check(REPO))


class TlsCause(unittest.TestCase):
    m = M["chain-unverified"]

    def judge(self, *fails):
        return jm.verdict(self.m, 101, harness(junit(list(fails)), [TESTS_FAILED]))

    def test_the_exact_cause_is_caught(self):
        self.assertEqual(self.judge(tls([jm.TOKEN_REFUSED]))[0], CAUGHT)

    def test_another_refusal_is_not(self):
        wrong = f"{PKG}.ApiException: capabilities: forbidden: the token lacks runtime:read"
        self.assertEqual(self.judge(tls([wrong]))[0], NOT)

    def test_another_operation_refused_is_not(self):
        wrong = jm.TOKEN_REFUSED.replace("capabilities:", "list_sessions:")
        self.assertEqual(self.judge(tls([wrong]))[0], NOT)

    def test_another_exception_is_not(self):
        wrong = f"{PKG}.UnexpectedAnswerException: capabilities: unauthenticated: a valid bearer token is required"
        self.assertEqual(self.judge(tls([wrong]))[0], NOT)

    def test_no_cause_is_not(self):
        v, detail = self.judge(tls([]))
        self.assertEqual(v, NOT)
        self.assertIn("caused by", detail)

    def test_the_cause_under_another_test_is_not(self):
        other = failure(
            "LiveTest", "theMockIsNamed", TLS_LINE,
            [f"{PKG}.LiveTest.theMockIsNamed(LiveTest.java:255)"], [jm.TOKEN_REFUSED],
        )
        v, detail = self.judge(tls([]), other)
        self.assertEqual(v, NOT)
        self.assertIn("unexpected failure: LiveTest.theMockIsNamed", detail)

    def test_the_cause_on_its_own_without_the_intended_test_is_not(self):
        other = failure(
            "LiveTest", "theHostNameIsChecked", TLS_LINE,
            [f"{PKG}.LiveTest.theHostNameIsChecked(LiveTest.java:275)"], [jm.TOKEN_REFUSED],
        )
        self.assertEqual(self.judge(other)[0], NOT)

    def test_the_same_failure_at_another_line_is_not(self):
        moved = tls([jm.TOKEN_REFUSED], frame=f"{PKG}.LiveTest.otherAuthoritiesAreRefused(LiveTest.java:267)")
        self.assertEqual(self.judge(moved)[0], NOT)


class ExtraFailures(unittest.TestCase):
    def test_an_unlisted_failure_is_not_caught(self):
        extra = failure(
            "LiveTest", "sessionsAreKeyedAndTenantBound", f"{jm.AFE}expected: <1> but was: <2>",
            [f"{PKG}.LiveTest.sessionsAreKeyedAndTenantBound(LiveTest.java:290)"],
        )
        text = harness(junit([tls([jm.TOKEN_REFUSED]), extra]), [TESTS_FAILED])
        v, detail = jm.verdict(M["chain-unverified"], 101, text)
        self.assertEqual(v, NOT)
        self.assertIn("unexpected failure: LiveTest.sessionsAreKeyedAndTenantBound", detail)

    def test_a_listed_related_failure_missing_is_not_caught(self):
        m = M["fresh-key-after-loss"]
        text = harness(junit([failure_of(m["intended"])]), [TESTS_FAILED])
        v, detail = jm.verdict(m, 101, text)
        self.assertEqual(v, NOT)
        self.assertIn("no failure of WireTest.noAnswer:251", detail)

    def test_a_related_test_failing_another_way_is_not_caught(self):
        m = M["fresh-key-after-loss"]
        for line, frame in [
            # another assertion in the same test
            (f"{jm.AFE}expected: <false> but was: <true>", f"{PKG}.WireTest.noAnswer(WireTest.java:252)"),
            # the same message, from another line
            (f"{jm.AFE}expected: <true> but was: <false>", f"{PKG}.WireTest.noAnswer(WireTest.java:258)"),
        ]:
            with self.subTest(frame):
                other = failure("WireTest", "noAnswer", line, [frame])
                text = harness(junit([failure_of(m["intended"]), other]), [TESTS_FAILED])
                self.assertEqual(jm.verdict(m, 101, text)[0], NOT)

    def test_the_intended_test_failing_another_way_is_not_caught(self):
        m = M["stale-epoch-refreshed"]
        w = dict(m["intended"], line=f"{jm.AFE}expected: <stale_epoch> but was: <unauthenticated>")
        self.assertEqual(jm.verdict(m, 101, harness(junit([failure_of(w)]), [TESTS_FAILED]))[0], NOT)

    def test_more_failures_counted_than_read_is_not_caught(self):
        m = M["stale-epoch-refreshed"]
        text = harness(junit([failure_of(m["intended"])], failed=2), [TESTS_FAILED])
        v, detail = jm.verdict(m, 101, text)
        self.assertEqual(v, NOT)
        self.assertIn("JUnit counts 2 failed tests, but 1 were read", detail)

    def test_a_failed_container_is_not_caught(self):
        m = M["stale-epoch-refreshed"]
        text = harness(junit([failure_of(m["intended"])], containers_failed=1), [TESTS_FAILED])
        self.assertEqual(jm.verdict(m, 101, text)[0], NOT)

    def test_a_harness_mutant_with_a_junit_failure_is_not_caught(self):
        extra = failure(
            "WireTest", "noAnswer", f"{jm.AFE}expected: <true> but was: <false>",
            [f"{PKG}.WireTest.noAnswer(WireTest.java:251)"],
        )
        text = harness(junit([extra], skipped=1), [
            f"assertion `left == right` failed: {HOME}: tests skipped\n  left: 1\n right: 0"
        ])
        self.assertEqual(jm.verdict(M["live-test-disabled"], 101, text)[0], NOT)

    def test_two_skipped_is_not_the_one_disabled(self):
        text = harness(junit(skipped=2), [
            f"assertion `left == right` failed: {HOME}: tests skipped\n  left: 2\n right: 0"
        ])
        self.assertEqual(jm.verdict(M["live-test-disabled"], 101, text)[0], NOT)

    def test_another_panic_is_not_caught(self):
        m = M["stale-epoch-refreshed"]
        report = junit([failure_of(m["intended"])])
        for panics in [
            [f"{HOME}: tests skipped"],
            [TESTS_FAILED, "a second panic"],
            [],
        ]:
            with self.subTest(panics):
                self.assertEqual(jm.verdict(m, 101, harness(report, panics))[0], NOT)


class OtherEnds(unittest.TestCase):
    def test_a_compile_error_is_not_compiled(self):
        for said in ["build.py: the client does not compile cleanly", "build.py: the tests do not compile cleanly"]:
            with self.subTest(said):
                text = f"error: cannot find symbol\n{said}\n" + harness("", [f"{HOME}: build.py failed"])
                self.assertEqual(jm.verdict(M["chain-unverified"], 101, text)[0], "NOT COMPILED")

    def test_a_timeout_is_hung_whatever_was_written(self):
        m = M["fresh-key-after-loss"]
        self.assertEqual(jm.verdict(m, None, as_listed(m))[0], "HUNG")

    def test_a_run_that_passed_survived(self):
        text = harness(junit(), passed=True)
        for m in jm.MUTANTS:
            with self.subTest(m["name"]):
                self.assertEqual(jm.verdict(m, 0, text)[0], "SURVIVED")


class Baseline(unittest.TestCase):
    def test_a_clean_run_passes(self):
        self.assertEqual(jm.baseline_passed(0, harness(junit(), passed=True)), (True, ""))

    def test_anything_else_does_not(self):
        m = M["stale-epoch-refreshed"]
        for name, code, text in [
            ("a failure", 101, as_listed(m)),
            ("a timeout", None, harness(junit(), passed=True)),
            ("exit 0, but JUnit counts a failure", 0, harness(junit(failed=1), passed=True)),
            ("exit 0, but a panic", 0, harness(junit(), [TESTS_FAILED], passed=True)),
        ]:
            with self.subTest(name):
                self.assertFalse(jm.baseline_passed(code, text)[0])


class Check(unittest.TestCase):
    def test_a_moved_assertion_fails_the_check(self):
        with tempfile.TemporaryDirectory() as t:
            for rel in ["clients/java", jm.HARNESS]:
                src = os.path.join(REPO, rel)
                dst = os.path.join(t, rel)
                if os.path.isdir(src):
                    shutil.copytree(src, dst, ignore=shutil.ignore_patterns("build"))
                else:
                    os.makedirs(os.path.dirname(dst), exist_ok=True)
                    shutil.copy(src, dst)
            self.assertTrue(jm.check(t))
            wire = os.path.join(t, "clients/java", jm.TESTS, "WireTest.java")
            with open(wire, encoding="utf-8") as f:
                text = f.read()
            with open(wire, "w", encoding="utf-8") as f:
                f.write("// one line more\n" + text)
            self.assertFalse(jm.check(t))

    def test_a_statement_spans_its_lines(self):
        src = "a;\n    assertEquals(\n            X, y());\nb;\n"
        self.assertEqual(jm.statement(src, 2), "assertEquals( X, y());")
        self.assertNotIn("b;", jm.statement(src, 2))


if __name__ == "__main__":
    unittest.main(verbosity=2)
