//! What a call may say about itself in an error or a log: the caller's command, cut short, with
//! no credential in it (`#coder-start` 8/10).

/// The longest command head an error or a report keeps, in characters.
pub const COMMAND_HEAD_CHARS: usize = 200;

/// The longest stderr tail a report keeps, in characters.
pub const STDERR_TAIL_CHARS: usize = 400;

const REDACTED: &str = "***";

/// `text` with the user-info of every `scheme://user:password@host` URL replaced by `***`, so a
/// credentialed URL (a token, a user and password) never reaches a log or an error. The value of
/// every assignment whose name names a secret — it contains `TOKEN`, `SECRET`, `PASSWORD` or
/// `PASSPHRASE`, or ends in `KEY` — is replaced the same way, in the bare, quoted and
/// login-shell-escaped forms a command carries it; the name stays.
pub fn scrub_credentials(text: &str) -> String {
    scrub_secret_assignments(&scrub_url_user_info(text))
}

fn scrub_url_user_info(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("://") {
        let authority_start = at + 3;
        out.push_str(&rest[..authority_start]);
        rest = &rest[authority_start..];
        let authority_end = rest
            .find(|c: char| c == '/' || c.is_whitespace() || matches!(c, '\'' | '"' | '?' | '#'))
            .unwrap_or(rest.len());
        let authority = &rest[..authority_end];
        match authority.rfind('@') {
            Some(at_sign) => {
                out.push_str(REDACTED);
                out.push_str(&authority[at_sign..]);
            }
            None => out.push_str(authority),
        }
        rest = &rest[authority_end..];
    }
    out.push_str(rest);
    out
}

fn is_secret_name(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    upper.contains("TOKEN")
        || upper.contains("SECRET")
        || upper.contains("PASSWORD")
        || upper.contains("PASSPHRASE")
        || upper.ends_with("KEY")
}

/// The value span of an assignment whose `=` is just before `start`: the value's content, and
/// where the whole value (quotes included) ends.
fn value_span(text: &str, start: usize) -> (usize, usize, usize) {
    let bytes = text.as_bytes();
    if text[start..].starts_with("'\\''") {
        let content_start = start + 4;
        return match text[content_start..].find("'\\''") {
            Some(end) => (content_start, content_start + end, content_start + end + 4),
            None => (content_start, text.len(), text.len()),
        };
    }
    if bytes.get(start) == Some(&b'\'') {
        let content_start = start + 1;
        return match text[content_start..].find('\'') {
            Some(end) => (content_start, content_start + end, content_start + end + 1),
            None => (content_start, text.len(), text.len()),
        };
    }
    if bytes.get(start) == Some(&b'"') {
        let content_start = start + 1;
        return match text[content_start..].find('"') {
            Some(end) => (content_start, content_start + end, content_start + end + 1),
            None => (content_start, text.len(), text.len()),
        };
    }
    let mut end = start;
    while end < text.len() {
        let byte = bytes[end];
        if byte.is_ascii_whitespace() || matches!(byte, b'\'' | b'"' | b';') {
            break;
        }
        end += 1;
    }
    (start, end, end)
}

fn scrub_secret_assignments(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut index = 0;
    while index < text.len() {
        let byte = bytes[index];
        let starts_name = (byte.is_ascii_alphabetic() || byte == b'_')
            && (index == 0
                || !(bytes[index - 1].is_ascii_alphanumeric() || bytes[index - 1] == b'_'));
        if !starts_name {
            let next = index + text[index..].chars().next().map_or(1, char::len_utf8);
            out.push_str(&text[index..next]);
            index = next;
            continue;
        }
        let mut name_end = index;
        while name_end < text.len()
            && (bytes[name_end].is_ascii_alphanumeric() || bytes[name_end] == b'_')
        {
            name_end += 1;
        }
        if bytes.get(name_end) != Some(&b'=') {
            out.push_str(&text[index..name_end]);
            index = name_end;
            continue;
        }
        let (assignment, next) = scrub_assignment(text, index, name_end);
        out.push_str(&assignment);
        index = next;
    }
    out
}

/// The assignment `text[name_start..]`, its value masked when its name names a secret, and where
/// the assignment ends.
fn scrub_assignment(text: &str, name_start: usize, name_end: usize) -> (String, usize) {
    let name = &text[name_start..name_end];
    let (content_start, content_end, value_end) = value_span(text, name_end + 1);
    let mut out = String::with_capacity(value_end - name_start);
    out.push_str(name);
    out.push('=');
    out.push_str(&text[name_end + 1..content_start]);
    if is_secret_name(name) && content_start < content_end {
        out.push_str(REDACTED);
    } else {
        out.push_str(&text[content_start..content_end]);
    }
    out.push_str(&text[content_end..value_end]);
    (out, value_end)
}

/// The first `max_chars` characters of `text`, marked when cut.
pub fn head(text: &str, max_chars: usize) -> String {
    match text.char_indices().nth(max_chars) {
        Some((cut, _)) => format!("{}...", &text[..cut]),
        None => text.to_string(),
    }
}

/// The last `max_chars` characters of `text`, marked when cut.
pub fn tail(text: &str, max_chars: usize) -> String {
    let total = text.chars().count();
    if total <= max_chars {
        return text.to_string();
    }
    let (cut, _) = text
        .char_indices()
        .nth(total - max_chars)
        .unwrap_or((0, ' '));
    format!("...{}", &text[cut..])
}

/// The caller's command as an error or a report may name it: scrubbed, then cut short.
pub fn command_head(command: &str) -> String {
    head(&scrub_credentials(command), COMMAND_HEAD_CHARS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    #[test]
    fn a_url_loses_its_user_info_and_keeps_its_host_and_path() {
        assert_eq!(
            scrub_credentials("git clone https://bot:s3cret@example.com/a/b.git /srv"),
            "git clone https://***@example.com/a/b.git /srv"
        );
    }

    #[test]
    fn a_url_without_user_info_is_unchanged() {
        let text = "fatal: unable to access 'https://example.com/a/b.git/'";
        assert_eq!(scrub_credentials(text), text);
    }

    #[test]
    fn a_bare_secret_assignment_keeps_its_name_and_masks_its_value() {
        assert_eq!(
            scrub_credentials(
                "env TDDY_REMOTE_SESSION_TOKEN=tok-7f3a9c PLAIN=kept claude --session-id s-1"
            ),
            "env TDDY_REMOTE_SESSION_TOKEN=*** PLAIN=kept claude --session-id s-1"
        );
    }

    #[test]
    fn a_quoted_secret_assignment_keeps_its_name_and_masks_its_value() {
        assert_eq!(
            scrub_credentials("env ANTHROPIC_API_KEY='sk-ant-123' APP_PASSWORD=\"hunter2\" claude"),
            "env ANTHROPIC_API_KEY='***' APP_PASSWORD=\"***\" claude"
        );
    }

    #[test]
    fn a_secret_assignment_inside_a_login_shell_keeps_its_name_and_masks_its_value() {
        assert_eq!(
            scrub_credentials(
                "exec \"${SHELL:-/bin/sh}\" -lc 'exec env -i TDDY_REMOTE_SESSION_TOKEN='\\''tok-7f3a9c'\\'' claude'"
            ),
            "exec \"${SHELL:-/bin/sh}\" -lc 'exec env -i TDDY_REMOTE_SESSION_TOKEN='\\''***'\\'' claude'"
        );
    }

    #[test]
    fn a_long_command_is_cut_at_a_character_boundary() {
        let long = "é".repeat(COMMAND_HEAD_CHARS + 5);
        assert_eq!(
            command_head(&long),
            format!("{}...", "é".repeat(COMMAND_HEAD_CHARS))
        );
    }
}
