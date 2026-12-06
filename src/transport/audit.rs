//! Supplementary Rust source-policy scanner distinguishing code/attributes
//! from comments, documentation, and string literals.
//!
//! NOTE: This audit complements (never substitutes for) Rust compiler lints
//! and independent code review of the FFI boundary.

#![forbid(unsafe_code)]

use std::fs;
use std::path::Path;

const APPROVED_UNSAFE_FILES: [&str; 3] = [
    "src/discovery/windows/ffi.rs",
    "src/transport/windows/ffi.rs",
    "src/transport/windows/tests/ffi.rs",
];

const REQUIRED_FORBID_MODULES: &[&str] = &[
    "src/capabilities.rs",
    "src/client/capabilities.rs",
    "src/client/tests/capabilities.rs",
    "src/discovery/parse.rs",
    "src/discovery/tests.rs",
    "src/discovery/windows/ffi/tests.rs",
    "src/transport/windows/tests/m6_capabilities.rs",
    "src/error.rs",
    "src/model.rs",
    "src/model/structured.rs",
    "src/client/mod.rs",
    "src/client/playback.rs",
    "src/client/library.rs",
    "src/client/categories.rs",
    "src/client/recording.rs",
    "src/client/selection.rs",
    "src/client/volume.rs",
    "src/client/status.rs",
    "src/client/config.rs",
    "src/client/state.rs",
    "src/client/worker.rs",
    "src/client/tests/mod.rs",
    "src/client/tests/mock_transport.rs",
    "src/client/tests/m5_wrappers.rs",
    "src/client/tests/lifecycle_epoch.rs",
    "src/client/tests/matrix.rs",
    "src/client/tests/win_teardown.rs",
    "src/protocol/mod.rs",
    "src/transport/policy.rs",
    "src/transport/audit.rs",
    "src/transport/stub.rs",
    "src/transport/windows/engine.rs",
    "src/transport/windows/retirement.rs",
    "src/transport/windows/tests/policy_audit.rs",
    "src/transport/windows/tests/fake_server.rs",
    "src/transport/windows/tests/m5_api.rs",
    "src/transport/windows/tests/pipe_exchange.rs",
    "src/transport/windows/tests/probes.rs",
];

/// Strips comments and string/byte/char literals from Rust source code so
/// lexical token audits inspect only active code and attribute tokens.
pub(crate) fn strip_comments_and_literals(src: &str) -> String {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len);
    let mut i = 0usize;

    while i < len {
        // Line comment (`// ... \n`)
        if bytes[i] == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            out.push(' ');
            continue;
        }

        // Nested block comment (`/* ... */`)
        if bytes[i] == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            let mut depth = 1usize;
            i += 2;
            while i < len && depth > 0 {
                if bytes[i] == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if bytes[i] == b'*' && i + 1 < len && bytes[i + 1] == b'/' {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            out.push(' ');
            continue;
        }

        // Raw string / raw byte / raw c-string literals (`r#*"..."#*`, `br#*"..."#*`, `cr#*"..."#*`)
        if let Some(next_i) = try_skip_raw_string(bytes, i) {
            i = next_i;
            out.push(' ');
            continue;
        }

        // Standard string / byte string / c-string literal (`"..."`, `b"..."`, `c"..."`)
        if let Some(str_start) = try_regular_string_quote(bytes, i) {
            i = skip_quoted(bytes, str_start, b'"');
            out.push(' ');
            continue;
        }

        // Byte literal (`b'x'`, `b'\''`) vs char literal (`'x'`, `'\\'`) vs lifetime (`'a`, `'_`)
        if let Some(char_start) = try_char_or_byte_literal_start(bytes, i) {
            i = skip_quoted(bytes, char_start, b'\'');
            out.push(' ');
            continue;
        }

        let ch = src[i..].chars().next().expect("valid UTF-8 char boundary");
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

fn try_skip_raw_string(bytes: &[u8], i: usize) -> Option<usize> {
    let mut cursor = i;
    if i > 0 && is_ident_continue(bytes[i - 1]) {
        return None;
    }
    if bytes[cursor] == b'b' || bytes[cursor] == b'c' {
        cursor += 1;
    }
    if cursor >= bytes.len() || bytes[cursor] != b'r' {
        return None;
    }
    cursor += 1;
    let mut hashes = 0usize;
    while cursor < bytes.len() && bytes[cursor] == b'#' {
        hashes += 1;
        cursor += 1;
    }
    if cursor >= bytes.len() || bytes[cursor] != b'"' {
        return None;
    }
    cursor += 1;

    while cursor < bytes.len() {
        if bytes[cursor] == b'"' {
            let mut matched = 0usize;
            while matched < hashes
                && cursor + 1 + matched < bytes.len()
                && bytes[cursor + 1 + matched] == b'#'
            {
                matched += 1;
            }
            if matched == hashes {
                return Some(cursor + 1 + hashes);
            }
        }
        cursor += 1;
    }
    Some(bytes.len())
}

fn try_regular_string_quote(bytes: &[u8], i: usize) -> Option<usize> {
    if bytes[i] == b'"' {
        return Some(i + 1);
    }
    if (bytes[i] == b'b' || bytes[i] == b'c')
        && (i == 0 || !is_ident_continue(bytes[i - 1]))
        && i + 1 < bytes.len()
        && bytes[i + 1] == b'"'
    {
        return Some(i + 2);
    }
    None
}

fn try_char_or_byte_literal_start(bytes: &[u8], i: usize) -> Option<usize> {
    let quote_pos = if bytes[i] == b'b'
        && (i == 0 || !is_ident_continue(bytes[i - 1]))
        && i + 1 < bytes.len()
        && bytes[i + 1] == b'\''
    {
        i + 1
    } else if bytes[i] == b'\'' {
        i
    } else {
        return None;
    };

    // Distinguish `'a` lifetime from `'a'` / `'\n'` / `'\u{...}'` char literal:
    // look ahead up to 16 bytes for a closing quote without hitting whitespace/newline.
    let mut k = quote_pos + 1;
    if k < bytes.len() && bytes[k] == b'\\' {
        k += 2;
        while k < bytes.len() && k - quote_pos < 16 {
            if bytes[k] == b'\'' {
                return Some(quote_pos + 1);
            }
            if bytes[k] == b'\n' || bytes[k] == b'\r' {
                return None;
            }
            k += 1;
        }
        return None;
    }
    // Single scalar char literal: next UTF-8 scalar followed immediately by `'`
    let rest = std::str::from_utf8(&bytes[k..]).ok()?;
    let ch = rest.chars().next()?;
    let after = k + ch.len_utf8();
    if after < bytes.len() && bytes[after] == b'\'' && ch != '\'' {
        return Some(quote_pos + 1);
    }
    None
}

fn skip_quoted(bytes: &[u8], mut cursor: usize, delim: u8) -> usize {
    while cursor < bytes.len() {
        if bytes[cursor] == b'\\' {
            cursor = (cursor + 2).min(bytes.len());
        } else if bytes[cursor] == delim {
            return cursor + 1;
        } else {
            cursor += 1;
        }
    }
    bytes.len()
}

fn is_ident_continue(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn contains_ident(code: &str, needle: &str) -> bool {
    let mut start = 0usize;
    let bytes = code.as_bytes();
    while let Some(pos) = code[start..].find(needle) {
        let abs = start + pos;
        let left_ok = abs == 0 || !is_ident_continue(bytes[abs - 1]);
        let right = abs + needle.len();
        let right_ok = right >= bytes.len() || !is_ident_continue(bytes[right]);
        if left_ok && right_ok {
            return true;
        }
        start = abs + 1;
    }
    false
}

fn normalized_code_tokens(src: &str) -> String {
    strip_comments_and_literals(src)
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect()
}

/// Audits all workspace `src/**/*.rs` files against the M3 `unsafe_code` policy.
pub(crate) fn verify_workspace_source_policy() -> Result<(), String> {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let src_dir = manifest_dir.join("src");
    let mut files = Vec::new();
    collect_rs_files(&src_dir, &mut files).map_err(|e| format!("walk error: {e}"))?;
    files.sort();

    for path in &files {
        let rel = path
            .strip_prefix(manifest_dir)
            .map_err(|e| format!("strip prefix: {e}"))?
            .to_string_lossy()
            .replace('\\', "/");
        let raw = fs::read_to_string(path).map_err(|e| format!("read {rel}: {e}"))?;
        let code = strip_comments_and_literals(&raw);
        let compact = normalized_code_tokens(&raw);

        if APPROVED_UNSAFE_FILES.contains(&rel.as_str()) {
            if !compact.contains("#![deny(unsafe_op_in_unsafe_fn)]") {
                return Err(format!("{rel}: missing `#![deny(unsafe_op_in_unsafe_fn)]`"));
            }
            if !compact.contains("#![allow(unsafe_code") {
                return Err(format!(
                    "{rel}: missing explicit `#![allow(unsafe_code, reason = ...)]`"
                ));
            }
            // Enforce narrow unsafe checks: never allow forbid(unsafe_code) confusion
            // or inner allow/expect relaxation on `unsafe_op_in_unsafe_fn`.
            if compact.contains("#![forbid(unsafe_code")
                || compact.contains("expect(unsafe_code")
                || compact.contains("allow(unsafe_op_in_unsafe_fn")
                || compact.contains("expect(unsafe_op_in_unsafe_fn")
            {
                return Err(format!("{rel}: unexpected unsafe lint attribute override"));
            }
        } else {
            if contains_ident(&code, "unsafe") {
                return Err(format!(
                    "{rel}: unapproved `unsafe` token found outside audited FFI modules"
                ));
            }
            if compact.contains("allow(unsafe_code")
                || compact.contains("expect(unsafe_code")
                || compact.contains("warn(unsafe_code")
            {
                return Err(format!(
                    "{rel}: unapproved unsafe_code lint relaxation found outside audited FFI modules"
                ));
            }
        }

        if REQUIRED_FORBID_MODULES.contains(&rel.as_str())
            && !compact.contains("#![forbid(unsafe_code)]")
        {
            return Err(format!(
                "{rel}: required safe module does not declare `#![forbid(unsafe_code)]`"
            ));
        }

        if (rel == "src/lib.rs"
            || rel == "src/discovery/mod.rs"
            || rel == "src/discovery/windows/mod.rs"
            || rel == "src/transport/mod.rs"
            || rel == "src/transport/windows/mod.rs"
            || rel == "src/transport/windows/tests/mod.rs")
            && !compact.contains("#![deny(unsafe_code)]")
        {
            return Err(format!(
                "{rel}: ancestor module must declare `#![deny(unsafe_code)]`"
            ));
        }
    }

    Ok(())
}

fn collect_rs_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let p = entry.path();
        if p.is_dir() {
            collect_rs_files(&p, out)?;
        } else if p.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(p);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{contains_ident, strip_comments_and_literals, verify_workspace_source_policy};

    #[test]
    fn lexer_distinguishes_comments_and_literals_from_real_unsafe_code() {
        let benign = r##"
            //! Docs mentioning `unsafe { }` and `#![allow(unsafe_code)]`.
            // Line comment `unsafe fn evil()`
            /* Outer comment /* nested unsafe impl Send */ still comment */
            const MSG: &str = "unsafe { ptr::read() } allow(unsafe_code)";
            const RAW: &str = r#"unsafe fn fake() { allow(unsafe_code) }"#;
            fn ok<'a>(_s: &'a str) -> char { '"' }
        "##;
        let stripped = strip_comments_and_literals(benign);
        assert!(!contains_ident(&stripped, "unsafe"));
        assert!(!stripped.contains("allow(unsafe_code)"));

        let naughty = r#"
            const COMMENT: &str = "clean";
            unsafe fn hidden_badness() {}
        "#;
        let stripped_bad = strip_comments_and_literals(naughty);
        assert!(contains_ident(&stripped_bad, "unsafe"));
    }

    #[test]
    fn portable_workspace_source_policy_enforces_narrow_unsafe_boundary() {
        verify_workspace_source_policy()
            .expect("workspace source files must uphold narrow unsafe boundary and forbid policy");
    }
}
