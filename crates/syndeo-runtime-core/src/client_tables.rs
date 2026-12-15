//! The operation and error tables as the native clients carry them.
//!
//! Each client has a generated source file holding the operations of
//! [`crate::ops::OPERATIONS`] and the codes of [`crate::error::ErrorCode`].
//! A test renders it from the tables and fails when the file differs, so a
//! client cannot drift from the server; `SYNDEO_BLESS=1 cargo test -p
//! syndeo-runtime-core` rewrites it.

use crate::error::ErrorCode;
use crate::ops::{Keyed, OPERATIONS};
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
    let mut s = String::new();
    s.push_str(
        "// Generated from crates/syndeo-runtime-core/src/ops.rs and error.rs. Do not\n\
         // edit: `SYNDEO_BLESS=1 cargo test -p syndeo-runtime-core` rewrites it, and a\n\
         // test fails when it and the tables differ.\n\n",
    );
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
}
