//! The operation and error tables as the native clients carry them.
//!
//! Each client has generated source holding the operations of
//! [`crate::ops::OPERATIONS`] and the codes of [`crate::error::ErrorCode`].
//! A test renders it from the tables and fails when a file differs, so a
//! client cannot drift from the server; `SYNDEO_BLESS=1 cargo test -p
//! syndeo-runtime-core` rewrites it.

use crate::error::ErrorCode;
use crate::ops::{Keyed, TransportRetry, OPERATIONS};
use std::fmt::Write as _;

/// `create_session` to `createSession`.
fn lower_camel(snake: &str) -> String {
    let mut out = String::with_capacity(snake.len());
    let mut upper = false;
    for c in snake.chars() {
        if c == '_' {
            upper = true;
        } else if upper {
            out.extend(c.to_uppercase());
            upper = false;
        } else {
            out.push(c);
        }
    }
    out
}

/// Swift's reserved words, which an identifier must quote with backticks.
const SWIFT_KEYWORDS: &[&str] = &[
    "Any",
    "Self",
    "as",
    "associatedtype",
    "await",
    "break",
    "case",
    "catch",
    "class",
    "continue",
    "default",
    "defer",
    "deinit",
    "do",
    "else",
    "enum",
    "extension",
    "fallthrough",
    "false",
    "fileprivate",
    "for",
    "func",
    "guard",
    "if",
    "import",
    "in",
    "init",
    "inout",
    "internal",
    "is",
    "let",
    "nil",
    "open",
    "operator",
    "precedencegroup",
    "private",
    "protocol",
    "public",
    "repeat",
    "rethrows",
    "return",
    "self",
    "static",
    "struct",
    "subscript",
    "super",
    "switch",
    "throw",
    "throws",
    "true",
    "try",
    "typealias",
    "var",
    "where",
    "while",
];

/// `create_session` as a Swift identifier: `createSession`, quoted if it is a
/// reserved word.
fn swift_ident(snake: &str) -> String {
    let name = lower_camel(snake);
    if SWIFT_KEYWORDS.contains(&name.as_str()) {
        format!("`{name}`")
    } else {
        name
    }
}

fn swift_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The Swift client's `Generated.swift`.
pub fn render_swift() -> String {
    let mut s = String::from(GENERATED);
    s.push_str("/// Every operation of API v1.\n");
    s.push_str("public enum Operation: String, CaseIterable, Sendable {\n");
    for op in OPERATIONS {
        let _ = writeln!(
            s,
            "    /// {}\n    case {} = {}",
            op.summary,
            swift_ident(op.name),
            swift_string(op.name)
        );
    }
    s.push_str("}\n\n");
    s.push_str("extension Operation {\n");
    s.push_str("    /// Its method, path template, idempotency rule and deadlines.\n");
    s.push_str("    public var spec: OperationSpec {\n        switch self {\n");
    for op in OPERATIONS {
        let keyed = match op.keyed {
            Keyed::No => ".no",
            Keyed::Optional => ".optional",
            Keyed::Required => ".required",
        };
        let _ = writeln!(
            s,
            "        case .{}:\n            OperationSpec(method: {}, path: {}, keyed: {keyed}, timeoutMs: {}, maxTimeoutMs: {})",
            swift_ident(op.name),
            swift_string(op.method),
            swift_string(op.path),
            op.timeout_ms,
            op.max_timeout_ms,
        );
    }
    s.push_str("        }\n    }\n}\n\n");
    s.push_str("extension ErrorCode {\n");
    for code in ErrorCode::ALL {
        let _ = writeln!(
            s,
            "    public static let {} = ErrorCode(rawValue: {})",
            swift_ident(code.as_str()),
            swift_string(code.as_str())
        );
    }
    s.push_str(
        "\n    /// Every code API v1 defines.\n    public static let all: [ErrorCode] = [\n",
    );
    for code in ErrorCode::ALL {
        let _ = writeln!(s, "        .{},", swift_ident(code.as_str()));
    }
    s.push_str("    ]\n}\n");
    s
}

/// The banner every generated file starts with.
const GENERATED: &str =
    "// Generated from crates/syndeo-runtime-core/src/ops.rs and error.rs. Do not\n\
     // edit: `SYNDEO_BLESS=1 cargo test -p syndeo-runtime-core` rewrites it, and a\n\
     // test fails when it and the tables differ.\n\n";

/// `create_session` as a Java constant: `CREATE_SESSION`. No Java keyword is
/// upper case, so none needs escaping.
fn java_constant(snake: &str) -> String {
    snake.to_ascii_uppercase()
}

fn java_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Text for a Javadoc comment: no HTML, and nothing that ends the comment.
fn javadoc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace("*/", "*&#47;")
        .replace('@', "&#64;")
}

/// The Java client's generated sources: `Operation.java` and
/// `ErrorCode.java`, each with its file name.
pub fn render_java() -> Vec<(&'static str, String)> {
    let mut op = String::from(GENERATED);
    op.push_str("package com.sum.syndeo.runtime;\n\n");
    op.push_str(
        "/**\n * Every operation of API v1: its method, path template, idempotency rule,\n * \
         deadlines, and what a client may do if no answer arrives.\n */\n",
    );
    op.push_str("public enum Operation {\n");
    for (i, o) in OPERATIONS.iter().enumerate() {
        let keyed = match o.keyed {
            Keyed::No => "Keyed.NO",
            Keyed::Optional => "Keyed.OPTIONAL",
            Keyed::Required => "Keyed.REQUIRED",
        };
        let retry = match o.transport_retry {
            TransportRetry::Safe => "IfNoAnswer.SAFE",
            TransportRetry::SameKey => "IfNoAnswer.SAME_KEY",
            TransportRetry::CheckState => "IfNoAnswer.CHECK_STATE",
        };
        let end = if i + 1 == OPERATIONS.len() { ';' } else { ',' };
        let _ = writeln!(
            op,
            "    /** {}. */\n    {}({}, {}, {}, {keyed}, {retry}, {}, {}){end}",
            javadoc(o.summary),
            java_constant(o.name),
            java_string(o.name),
            java_string(o.method),
            java_string(o.path),
            o.timeout_ms,
            o.max_timeout_ms,
        );
    }
    op.push_str(
        "
    private final String wireName;
    private final String method;
    private final String path;
    private final Keyed keyed;
    private final IfNoAnswer ifNoAnswer;
    private final int timeoutMs;
    private final int maxTimeoutMs;

    Operation(
            String wireName,
            String method,
            String path,
            Keyed keyed,
            IfNoAnswer ifNoAnswer,
            int timeoutMs,
            int maxTimeoutMs) {
        this.wireName = wireName;
        this.method = method;
        this.path = path;
        this.keyed = keyed;
        this.ifNoAnswer = ifNoAnswer;
        this.timeoutMs = timeoutMs;
        this.maxTimeoutMs = maxTimeoutMs;
    }

    /** Its name in API v1, for example {@code create_session}. */
    public String wireName() {
        return wireName;
    }

    /** The HTTP method. */
    public String method() {
        return method;
    }

    /** The path template; {@code {session}}, {@code {tab}}, {@code {stream}} and {@code {actor}} are identifiers. */
    public String path() {
        return path;
    }

    /** Whether it takes an {@code Idempotency-Key}. */
    public Keyed keyed() {
        return keyed;
    }

    /** What a client may do if it gets no answer at all. */
    public IfNoAnswer ifNoAnswer() {
        return ifNoAnswer;
    }

    /** The runtime's deadline when the request names none, in milliseconds. */
    public int timeoutMs() {
        return timeoutMs;
    }

    /** The longest deadline a request may ask for, in milliseconds. */
    public int maxTimeoutMs() {
        return maxTimeoutMs;
    }
}
",
    );

    let mut err = String::from(GENERATED);
    err.push_str("package com.sum.syndeo.runtime;\n\n");
    err.push_str("import java.util.List;\nimport java.util.Objects;\n\n");
    err.push_str(
        "/**\n * An error code. Codes this client does not know still decode, so a newer\n * \
         runtime's errors reach the caller intact; compare with {@link #equals}.\n *\n * \
         @param value the code as the runtime sends it\n */\n",
    );
    err.push_str("public record ErrorCode(String value) {\n");
    err.push_str(
        "    /** @param value the code as the runtime sends it */\n    public ErrorCode {\n        \
         Objects.requireNonNull(value, \"value\");\n    }\n\n",
    );
    for code in ErrorCode::ALL {
        let _ = writeln!(
            err,
            "    /** {}. */\n    public static final ErrorCode {} = new ErrorCode({});\n",
            javadoc(code.as_str()),
            java_constant(code.as_str()),
            java_string(code.as_str())
        );
    }
    err.push_str("    /** Every code API v1 defines. */\n    public static final List<ErrorCode> ALL =\n            List.of(\n");
    for (i, code) in ErrorCode::ALL.iter().enumerate() {
        let end = if i + 1 == ErrorCode::ALL.len() {
            ");"
        } else {
            ","
        };
        let _ = writeln!(
            err,
            "                    {}{end}",
            java_constant(code.as_str())
        );
    }
    err.push_str(
        "\n    @Override\n    public String toString() {\n        return value;\n    }\n}\n",
    );

    vec![("Operation.java", op), ("ErrorCode.java", err)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_become_swift_identifiers() {
        assert_eq!(lower_camel("create_session"), "createSession");
        assert_eq!(lower_camel("type"), "type");
        assert_eq!(lower_camel("send_pointer_input"), "sendPointerInput");
        assert_eq!(swift_ident("internal"), "`internal`");
        assert_eq!(swift_ident("not_found"), "notFound");
    }

    /// clients/swift carries the rendered tables; this fails when either side
    /// changes without the other.
    #[test]
    fn the_swift_client_carries_the_tables() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../clients/swift/Sources/SyndeoRuntime/Generated.swift"
        );
        let rendered = render_swift();
        let current = std::fs::read_to_string(path).unwrap_or_default();
        if current != rendered {
            if std::env::var_os("SYNDEO_BLESS").is_some() {
                std::fs::write(path, rendered).unwrap();
            } else {
                panic!("{path} is out of date; rerun with SYNDEO_BLESS=1");
            }
        }
    }

    #[test]
    fn names_become_java_constants() {
        assert_eq!(java_constant("create_session"), "CREATE_SESSION");
        assert_eq!(java_constant("type"), "TYPE");
        assert_eq!(javadoc("a <b> & */ @c"), "a &lt;b&gt; &amp; *&#47; &#64;c");
    }

    /// clients/java carries the rendered tables; this fails when either side
    /// changes without the other.
    #[test]
    fn the_java_client_carries_the_tables() {
        let dir = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../clients/java/src/main/java/com/sum/syndeo/runtime"
        );
        let bless = std::env::var_os("SYNDEO_BLESS").is_some();
        for (name, rendered) in render_java() {
            let path = format!("{dir}/{name}");
            let current = std::fs::read_to_string(&path).unwrap_or_default();
            if current != rendered {
                if bless {
                    std::fs::write(&path, rendered).unwrap();
                } else {
                    panic!("{path} is out of date; rerun with SYNDEO_BLESS=1");
                }
            }
        }
    }
}
