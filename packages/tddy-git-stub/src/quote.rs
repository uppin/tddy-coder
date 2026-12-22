//! git's C-style path quoting (`core.quotePath` on): paths with special or non-ASCII bytes are
//! written inside double quotes with backslash escapes.

/// `path` as `status` and `ls-files` print it. With `quote_space`, a space also forces quotes
/// (the short status format does that).
pub fn quote_path(path: &str, quote_space: bool) -> String {
    let needs = path.bytes().any(|b| {
        !(0x20..0x7f).contains(&b) || b == b'"' || b == b'\\' || (quote_space && b == b' ')
    });
    if !needs {
        return path.to_string();
    }
    let mut out = String::from("\"");
    for b in path.bytes() {
        match b {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            0x07 => out.push_str("\\a"),
            0x08 => out.push_str("\\b"),
            b'\t' => out.push_str("\\t"),
            b'\n' => out.push_str("\\n"),
            0x0b => out.push_str("\\v"),
            0x0c => out.push_str("\\f"),
            b'\r' => out.push_str("\\r"),
            b if !(0x20..0x7f).contains(&b) => out.push_str(&format!("\\{b:03o}")),
            b => out.push(b as char),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_paths_are_left_alone_and_special_ones_are_escaped() {
        // Given / When / Then
        assert_eq!(quote_path("a/b.txt", true), "a/b.txt");
        assert_eq!(quote_path("a b", false), "a b");
        assert_eq!(quote_path("a b", true), "\"a b\"");
        assert_eq!(quote_path("t\"q", false), "\"t\\\"q\"");
        assert_eq!(quote_path("é", false), "\"\\303\\251\"");
    }
}
