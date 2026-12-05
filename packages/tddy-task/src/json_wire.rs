//! The JSON the task store writes and reads: a kept task's `task.json` and a log's `log.jsonl`
//! carry only strings, integers and booleans, and `tddy-task` has no `serde` dependency — so the
//! format is encoded and decoded here, by hand, in one place.

use std::collections::BTreeMap;

/// A decoded JSON value — only what the store and the line log ever need. There is no `Null`:
/// optional fields are simply absent, which the readers treat through [`Json::get`].
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Json {
    Str(String),
    Num(i64),
    Bool(bool),
    Obj(Vec<(String, Json)>),
}

impl Json {
    /// The value of `key` in an object; `None` for other kinds or an absent key.
    pub(crate) fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(fields) => fields.iter().find(|(name, _)| name == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// The string this value holds.
    pub(crate) fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(text) => Some(text),
            _ => None,
        }
    }

    /// The integer this value holds.
    pub(crate) fn as_i64(&self) -> Option<i64> {
        match self {
            Json::Num(value) => Some(*value),
            _ => None,
        }
    }
}

/// A string-to-string map as a JSON object, keys in map order.
pub(crate) fn object_from_map(map: &BTreeMap<String, String>) -> String {
    let fields: Vec<String> = map
        .iter()
        .map(|(key, value)| format!("{}:{}", quoted(key), quoted(value)))
        .collect();
    format!("{{{}}}", fields.join(","))
}

/// `text` as a quoted, escaped JSON string.
pub(crate) fn quoted(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len() + 2);
    escaped.push('"');
    for character in text.chars() {
        match character {
            '"' => escaped.push_str("\\\""),
            '\\' => escaped.push_str("\\\\"),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            '\u{08}' => escaped.push_str("\\b"),
            '\u{0C}' => escaped.push_str("\\f"),
            character if (character as u32) < 0x20 => {
                escaped.push_str(&format!("\\u{:04x}", character as u32))
            }
            character => escaped.push(character),
        }
    }
    escaped.push('"');
    escaped
}

/// Parse `text` as one JSON value. Only the shapes this crate writes are accepted: an object
/// whose fields are strings, integers or booleans, possibly nested one level deep.
pub(crate) fn parse(text: &str) -> Result<Json, String> {
    let mut parser = Parser {
        bytes: text.as_bytes(),
        pos: 0,
    };
    parser.skip_whitespace();
    let value = parser.parse_value()?;
    parser.skip_whitespace();
    if parser.pos != parser.bytes.len() {
        return Err(format!("trailing characters at byte {}", parser.pos));
    }
    Ok(value)
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn expect(&mut self, byte: u8, what: &str) -> Result<(), String> {
        if self.peek() == Some(byte) {
            self.pos += 1;
            Ok(())
        } else {
            Err(format!("expected {what} at byte {}", self.pos))
        }
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.pos += 1;
        }
    }

    fn literal(&mut self, expected: &str) -> Result<(), String> {
        if self.bytes[self.pos..].starts_with(expected.as_bytes()) {
            self.pos += expected.len();
            Ok(())
        } else {
            Err(format!("expected {expected:?} at byte {}", self.pos))
        }
    }

    fn parse_value(&mut self) -> Result<Json, String> {
        match self.peek() {
            Some(b'"') => Ok(Json::Str(self.parse_string()?)),
            Some(b'{') => self.parse_object(),
            Some(b't') => {
                self.literal("true")?;
                Ok(Json::Bool(true))
            }
            Some(b'f') => {
                self.literal("false")?;
                Ok(Json::Bool(false))
            }
            Some(b'-' | b'0'..=b'9') => Ok(Json::Num(self.parse_number()?)),
            other => Err(format!("unexpected byte {other:?} at byte {}", self.pos)),
        }
    }

    fn parse_object(&mut self) -> Result<Json, String> {
        self.expect(b'{', "'{'")?;
        let mut fields = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Json::Obj(fields));
        }
        loop {
            self.skip_whitespace();
            let key = self.parse_string()?;
            self.skip_whitespace();
            self.expect(b':', "':'")?;
            self.skip_whitespace();
            let value = self.parse_value()?;
            fields.push((key, value));
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Json::Obj(fields));
                }
                _ => return Err(format!("expected ',' or '}}' at byte {}", self.pos)),
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.expect(b'"', "a string")?;
        let mut text = String::new();
        loop {
            let byte = self
                .peek()
                .ok_or_else(|| "unterminated string".to_string())?;
            self.pos += 1;
            match byte {
                b'"' => return Ok(text),
                b'\\' => {
                    let escape = self
                        .peek()
                        .ok_or_else(|| "unterminated escape".to_string())?;
                    self.pos += 1;
                    match escape {
                        b'"' => text.push('"'),
                        b'\\' => text.push('\\'),
                        b'/' => text.push('/'),
                        b'b' => text.push('\u{08}'),
                        b'f' => text.push('\u{0C}'),
                        b'n' => text.push('\n'),
                        b'r' => text.push('\r'),
                        b't' => text.push('\t'),
                        b'u' => text.push(self.parse_unicode_escape()?),
                        other => return Err(format!("unknown escape \\{}", other as char)),
                    }
                }
                byte if byte < 0x20 => {
                    return Err(format!("control byte {byte:#x} inside a string"))
                }
                _ => {
                    // The byte starts a UTF-8 sequence; copy it and its continuation bytes whole.
                    let start = self.pos - 1;
                    let width = utf8_width(byte);
                    let end = start + width;
                    if end > self.bytes.len() {
                        return Err("truncated UTF-8 sequence".to_string());
                    }
                    let chunk = std::str::from_utf8(&self.bytes[start..end])
                        .map_err(|error| error.to_string())?;
                    text.push_str(chunk);
                    self.pos = end;
                }
            }
        }
    }

    fn parse_unicode_escape(&mut self) -> Result<char, String> {
        let hex = self
            .bytes
            .get(self.pos..self.pos + 4)
            .ok_or_else(|| "truncated \\u escape".to_string())?;
        self.pos += 4;
        let first = u32::from_str_radix(std::str::from_utf8(hex).map_err(|e| e.to_string())?, 16)
            .map_err(|e| e.to_string())?;
        // A surrogate pair encodes one character outside the BMP.
        if (0xD800..0xDC00).contains(&first) {
            self.expect(b'\\', "a low surrogate escape")?;
            self.expect(b'u', "a low surrogate escape")?;
            let hex = self
                .bytes
                .get(self.pos..self.pos + 4)
                .ok_or_else(|| "truncated surrogate pair".to_string())?;
            self.pos += 4;
            let second =
                u32::from_str_radix(std::str::from_utf8(hex).map_err(|e| e.to_string())?, 16)
                    .map_err(|e| e.to_string())?;
            let code = 0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00);
            char::from_u32(code).ok_or_else(|| "invalid surrogate pair".to_string())
        } else {
            char::from_u32(first).ok_or_else(|| "invalid \\u escape".to_string())
        }
    }

    fn parse_number(&mut self) -> Result<i64, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        if self.pos == start {
            return Err(format!("expected a number at byte {start}"));
        }
        std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|e| e.to_string())?
            .parse::<i64>()
            .map_err(|e| format!("number out of range: {e}"))
    }
}

/// The byte width of the UTF-8 sequence `first` starts.
fn utf8_width(first: u8) -> usize {
    match first {
        0x00..=0x7F => 1,
        0xC0..=0xDF => 2,
        0xE0..=0xEF => 3,
        _ => 4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_a_line_holding_quotes_backslashes_and_line_breaks() {
        // Given — a log line with every character JSON escaping must survive
        let line = "he said \"hi\\there\"\nand left\ttabbed\u{1}done";

        // When — the line is quoted and parsed back
        let parsed = parse(&quoted(line)).expect("the quoted line parses");

        // Then
        assert_eq!(parsed.as_str(), Some(line));
    }

    #[test]
    fn round_trips_a_label_map_through_its_object_form() {
        // Given — labels whose values carry characters the escaping must survive
        let mut labels = BTreeMap::new();
        labels.insert("host".to_string(), "laptop/vm\"build-box\"".to_string());
        labels.insert("note".to_string(), "line one\nline two".to_string());

        // When
        let parsed = parse(&object_from_map(&labels)).expect("the object parses");

        // Then
        assert_eq!(
            parsed.get("host").and_then(Json::as_str),
            Some("laptop/vm\"build-box\"")
        );
        assert_eq!(
            parsed.get("note").and_then(Json::as_str),
            Some("line one\nline two")
        );
    }
}
