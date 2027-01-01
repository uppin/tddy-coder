//! A `BUILD.bazel` read and edited as far as a cross-crate move needs: its rule calls, their names and
//! their label lists.
//!
//! Not a Starlark parser. It tracks strings, comments and brackets, which is enough to find a call, an
//! attribute in it and a list in the attribute's value, and to add to that list without disturbing the
//! rest of the file. A value with no list to add to is given one (`<value> + [...]`).

use std::ops::Range;

/// A top-level call of a build file: `rule(...)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Call {
    pub rule: String,
    /// The bytes between its parentheses.
    pub body: Range<usize>,
}

/// One `name = value` argument of a call.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Attribute {
    name: String,
    value: Range<usize>,
}

/// A significant character of a build file: not whitespace, not in a comment, and a whole string as the
/// one `"` at its end.
#[derive(Debug, Clone, Copy)]
struct Token {
    at: usize,
    what: char,
}

/// The significant characters of `text`.
fn tokens(text: &str) -> Vec<Token> {
    let mut found = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some((at, what)) = chars.next() {
        match what {
            '#' => while chars.next_if(|(_, next)| *next != '\n').is_some() {},
            '"' | '\'' => {
                let mut end = at;
                let mut escaped = false;
                for (next_at, next) in chars.by_ref() {
                    end = next_at;
                    if !escaped && next == what {
                        break;
                    }
                    escaped = !escaped && next == '\\';
                }
                found.push(Token { at: end, what: '"' });
            }
            what if !what.is_whitespace() => found.push(Token { at, what }),
            _ => {}
        }
    }
    found
}

/// How `what` changes the depth of brackets.
fn depth_change(what: char) -> i32 {
    match what {
        '(' | '[' | '{' => 1,
        ')' | ']' | '}' => -1,
        _ => 0,
    }
}

/// The identifier that ends right before byte `end` of `text`.
fn identifier_before(text: &str, end: usize) -> &str {
    let head = text[..end].trim_end();
    let start = head
        .rfind(|c: char| !(c.is_alphanumeric() || c == '_'))
        .map_or(0, |at| at + 1);
    &head[start..]
}

/// Every top-level call of `text`, in order.
pub(crate) fn calls(text: &str) -> Vec<Call> {
    let mut found = Vec::new();
    let mut depth = 0;
    let mut open: Option<(String, usize)> = None;
    for token in tokens(text) {
        if depth == 0 && token.what == '(' {
            open = Some((identifier_before(text, token.at).to_string(), token.at + 1));
        }
        depth += depth_change(token.what);
        if depth == 0 && token.what == ')' {
            if let Some((rule, start)) = open.take() {
                found.push(Call {
                    rule,
                    body: start..token.at,
                });
            }
        }
    }
    found
}

/// The arguments of `call` that are written `name = value`.
fn attributes(text: &str, call: &Call) -> Vec<Attribute> {
    let body = &text[call.body.clone()];
    let mut found = Vec::new();
    let mut depth = 0;
    let mut start = 0;
    let all = tokens(body);
    let ends = all
        .iter()
        .filter(|token| {
            depth += depth_change(token.what);
            depth == 0 && token.what == ','
        })
        .map(|token| token.at)
        .chain([body.len()])
        .collect::<Vec<_>>();
    for end in ends {
        let argument = start..end;
        start = end + 1;
        let Some(equals) = tokens(&body[argument.clone()])
            .iter()
            .find(|token| token.what == '=')
            .map(|token| argument.start + token.at)
        else {
            continue;
        };
        let value = equals + 1..argument.end;
        found.push(Attribute {
            name: identifier_before(body, equals).to_string(),
            value: call.body.start + value.start..call.body.start + value.end,
        });
    }
    found
}

/// The string `name = "..."` gives `call`.
pub(crate) fn name_of(text: &str, call: &Call) -> Option<String> {
    string_of(text, call, "name")
}

/// The string `attribute = "..."` gives `call`.
pub(crate) fn string_of(text: &str, call: &Call, attribute: &str) -> Option<String> {
    let found = attributes(text, call)
        .into_iter()
        .find(|found| found.name == attribute)?;
    strings_in(&text[found.value]).into_iter().next()
}

/// Whether `call` is given `attribute = True`.
pub(crate) fn is_true(text: &str, call: &Call, attribute: &str) -> bool {
    attributes(text, call)
        .iter()
        .any(|found| found.name == attribute && text[found.value.clone()].trim() == "True")
}

/// Whether `call` is given `name = ...`.
pub(crate) fn has_attribute(text: &str, call: &Call, name: &str) -> bool {
    attributes(text, call)
        .iter()
        .any(|attribute| attribute.name == name)
}

/// The contents of every string literal in `text`.
pub(crate) fn strings_in(text: &str) -> Vec<String> {
    tokens(text)
        .iter()
        .filter(|token| token.what == '"')
        .filter_map(|token| {
            let quote = text[..=token.at].chars().next_back()?;
            let start = text[..token.at].rfind(quote)? + 1;
            Some(text[start..token.at].to_string())
        })
        .collect()
}

/// The labels `call`'s `attribute` lists, none when it has no such attribute.
pub(crate) fn labels_of(text: &str, call: &Call, attribute: &str) -> Vec<String> {
    attributes(text, call)
        .into_iter()
        .filter(|found| found.name == attribute)
        .flat_map(|found| strings_in(&text[found.value]))
        .collect()
}

/// `text` with `labels` added to `attribute` of its `index`th call. A label the attribute already
/// lists, in either spelling of a package's own target, is not added again.
pub(crate) fn with_labels(text: &str, index: usize, attribute: &str, labels: &[String]) -> String {
    let Some(call) = calls(text).into_iter().nth(index) else {
        return text.to_string();
    };
    let listed = labels_of(text, &call, attribute);
    let new: Vec<&String> = labels
        .iter()
        .filter(|label| !listed.iter().any(|held| same_target(held, label)))
        .collect();
    if new.is_empty() {
        return text.to_string();
    }
    match attributes(text, &call)
        .into_iter()
        .find(|found| found.name == attribute)
    {
        Some(found) => match list_in(text, &found.value) {
            Some(list) => into_list(text, &list, &new),
            None => {
                let end = found.value.start + text[found.value.clone()].trim_end().len();
                spliced(text, end, &format!(" + [{}]", quoted(&new).join(", ")))
            }
        },
        None => with_attribute(text, &call, attribute, &new),
    }
}

/// Whether two labels name one target: `//a/b` and `//a/b:b` do.
fn same_target(one: &str, other: &str) -> bool {
    let full = |label: &str| match (label.contains(':'), label.rsplit('/').next()) {
        (false, Some(last)) => format!("{label}:{last}"),
        _ => label.to_string(),
    };
    full(one) == full(other)
}

fn quoted(labels: &[&String]) -> Vec<String> {
    labels.iter().map(|label| format!("\"{label}\"")).collect()
}

fn spliced(text: &str, at: usize, inserted: &str) -> String {
    format!("{}{inserted}{}", &text[..at], &text[at..])
}

/// The last list literal of `value`, from its `[` to its `]`.
fn list_in(text: &str, value: &Range<usize>) -> Option<Range<usize>> {
    let mut depth = 0;
    let mut open = None;
    let mut found = None;
    for token in tokens(&text[value.clone()]) {
        if token.what == '[' && depth == 0 {
            open = Some(value.start + token.at);
        }
        depth += depth_change(token.what);
        if token.what == ']' && depth == 0 {
            found = open.map(|open| open..value.start + token.at);
        }
    }
    found
}

/// The leading whitespace of the line byte `at` is on, when nothing else precedes `at` on it.
fn indentation_before(text: &str, at: usize) -> Option<&str> {
    let line = &text[text[..at].rfind('\n').map_or(0, |newline| newline + 1)..at];
    line.trim().is_empty().then_some(line)
}

/// `text` with `labels` added at the end of the list whose brackets `list` spans, one to a line when
/// the list is already written so.
fn into_list(text: &str, list: &Range<usize>, labels: &[&String]) -> String {
    let close = list.end;
    let last = tokens(&text[list.start + 1..close])
        .last()
        .map(|token| (list.start + 1 + token.at, token.what));
    let needs_comma = last.is_some_and(|(_, what)| what != ',');
    match indentation_before(text, close) {
        Some(indent) => {
            let lines: String = quoted(labels)
                .iter()
                .map(|label| format!("{indent}    {label},\n"))
                .collect();
            let added = spliced(text, close - indent.len(), &lines);
            match last {
                Some((at, _)) if needs_comma => spliced(&added, at + 1, ","),
                _ => added,
            }
        }
        None => {
            let separator = match last {
                None => "",
                Some(_) if needs_comma => ", ",
                Some(_) => " ",
            };
            spliced(
                text,
                close,
                &format!("{separator}{}", quoted(labels).join(", ")),
            )
        }
    }
}

/// `text` with `attribute = [labels]` added as `call`'s last argument.
fn with_attribute(text: &str, call: &Call, attribute: &str, labels: &[&String]) -> String {
    let quoted = quoted(labels);
    with_argument(text, call, attribute, |indent| match indent {
        Some(indent) => {
            let lines: String = quoted
                .iter()
                .map(|label| format!("{indent}        {label},\n"))
                .collect();
            format!("[\n{lines}{indent}    ]")
        }
        None => format!("[{}]", quoted.join(", ")),
    })
}

/// `text` with `attribute = True` added as the last argument of its call number `index`.
pub(crate) fn with_flag(text: &str, index: usize, attribute: &str) -> String {
    match calls(text).get(index) {
        Some(call) => with_argument(text, call, attribute, |_| "True".to_string()),
        None => text.to_string(),
    }
}

/// `text` with `attribute` added as `call`'s last argument. `value` writes what it is set to, given
/// the indentation of a call written one argument to a line.
fn with_argument(
    text: &str,
    call: &Call,
    attribute: &str,
    value: impl Fn(Option<&str>) -> String,
) -> String {
    let close = call.body.end;
    let last = tokens(&text[call.body.clone()])
        .last()
        .map(|token| (call.body.start + token.at, token.what));
    let needs_comma = last.is_some_and(|(_, what)| what != ',');
    match indentation_before(text, close) {
        Some(indent) => {
            let argument = format!("{indent}    {attribute} = {},\n", value(Some(indent)));
            let added = spliced(text, close - indent.len(), &argument);
            match last {
                Some((at, _)) if needs_comma => spliced(&added, at + 1, ","),
                _ => added,
            }
        }
        None => {
            let separator = if needs_comma { ", " } else { "" };
            spliced(
                text,
                close,
                &format!("{separator}{attribute} = {}", value(None)),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A_CRATE: &str = r#"load("//bazel:rust.bzl", "tddy_rust_crate")

# A comment with a ) and a "quote.
tddy_rust_crate(
    name = "destination",
    deps = [
        "//crates/shared",  # why
        "//crates/clock/contract:clock-contract"
    ],
)
"#;

    fn labels(labels: &[&str]) -> Vec<String> {
        labels.iter().map(|label| label.to_string()).collect()
    }

    #[test]
    fn reads_the_rule_and_the_name_of_each_call() {
        // When the calls are read
        let found: Vec<(String, Option<String>)> = calls(A_CRATE)
            .iter()
            .map(|call| (call.rule.clone(), name_of(A_CRATE, call)))
            .collect();

        // Then the load and the crate are two, and only the crate is named
        assert_eq!(
            found,
            [
                ("load".to_string(), None),
                (
                    "tddy_rust_crate".to_string(),
                    Some("destination".to_string())
                ),
            ]
        );
    }

    #[test]
    fn adds_a_label_to_a_list_written_one_to_a_line() {
        // When a dependency is added
        let edited = with_labels(A_CRATE, 1, "deps", &labels(&["//crates/origin"]));

        // Then it follows the last one, which gets the comma it was missing
        assert_eq!(
            edited,
            A_CRATE.replace(
                "clock-contract\"\n    ],",
                "clock-contract\",\n        \"//crates/origin\",\n    ],"
            )
        );
    }

    #[test]
    fn adds_an_attribute_the_call_does_not_have() {
        // When a test dependency is added
        let edited = with_labels(A_CRATE, 1, "dev_deps", &labels(&["//crates/origin"]));

        // Then the call gains the attribute
        assert_eq!(
            edited,
            A_CRATE.replace(
                "    ],\n)",
                "    ],\n    dev_deps = [\n        \"//crates/origin\",\n    ],\n)"
            )
        );
    }

    #[test]
    fn leaves_a_label_the_list_holds_in_another_spelling() {
        // When a listed target is added by its long name
        let edited = with_labels(A_CRATE, 1, "deps", &labels(&["//crates/shared:shared"]));

        // Then nothing changes
        assert_eq!(edited, A_CRATE);
    }

    #[test]
    fn adds_to_lists_and_calls_written_on_one_line() {
        // Given
        let text = "rust_library(name = \"a\", deps = [\"//b\"])\n";

        // When a dependency and a test dependency are added
        let edited = with_labels(
            &with_labels(text, 0, "deps", &labels(&["//c"])),
            0,
            "dev_deps",
            &labels(&["//d"]),
        );

        // Then both are written inline
        assert_eq!(
            edited,
            "rust_library(name = \"a\", deps = [\"//b\", \"//c\"], dev_deps = [\"//d\"])\n"
        );
    }

    #[test]
    fn gives_a_value_with_no_list_one_to_hold_the_label() {
        // Given
        let text = "rust_library(\n    name = \"a\",\n    deps = DEPS,\n)\n";

        // When a dependency is added
        let edited = with_labels(text, 0, "deps", &labels(&["//c"]));

        // Then the value is extended
        assert_eq!(edited, text.replace("DEPS", "DEPS + [\"//c\"]"));
    }
}
