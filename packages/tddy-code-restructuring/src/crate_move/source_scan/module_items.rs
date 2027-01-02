use super::DEFINING_KEYWORDS;

use super::Kind;

use super::Scan;

use super::UseLeaf;

use std::ops::Range;

/// A `mod` a module declares, inline or backed by a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ChildModule {
    pub(crate) name: String,
    /// The span between an inline module's braces; `None` for `mod name;`.
    pub(crate) body: Option<Range<usize>>,
    /// Whether it is written plain `pub mod`, which is what makes it nameable from another crate.
    /// `pub(crate)`, `pub(super)`, `pub(in …)` and no visibility at all all read as not `pub`.
    pub(crate) is_public: bool,
    /// The value of a `#[path = "…"]` attribute attached to the declaration, read from the raw
    /// text. rustc resolves such a module's file relative to the directory of the file that
    /// declares it, not to the module's own children directory, so the file lookup needs the
    /// attribute rather than the name alone.
    pub(crate) path: Option<String>,
    /// The span of that attribute's literal, quotes included.
    pub(crate) path_literal: Option<Range<usize>>,
    /// Where the declaration starts, behind its attributes and in front of its visibility.
    pub(crate) declared_at: usize,
}

/// What a module's own text declares at its top level.
#[derive(Debug, Default)]
pub(crate) struct ModuleItems {
    pub(crate) children: Vec<ChildModule>,
    pub(crate) uses: Vec<UseLeaf>,
    /// Names of the items it defines: functions, types, traits, constants, statics, macros.
    pub(crate) defined: Vec<String>,
}

/// The top level of a module's text: its `mod`s, its `use`s and the items it defines.
pub(crate) fn items_of_module(text: &str) -> ModuleItems {
    let scan = Scan::of(text);
    let mut items = ModuleItems::default();
    let mut depth = 0usize;
    let mut open_child: Option<usize> = None;
    let mut at = 0usize;

    while at < scan.tokens.len() {
        let token = scan.tokens[at];
        match token.kind {
            Kind::Punct(b'{') => depth += 1,
            Kind::Punct(b'}') => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    if let Some(child) = open_child.take() {
                        if let Some(body) = items.children[child].body.as_mut() {
                            body.end = token.start;
                        }
                    }
                }
            }
            Kind::Ident if depth == 0 => match scan.text(token) {
                "mod" => {
                    record_child_module(&scan, &mut items, &mut open_child, at);
                }
                "use" => {
                    at = read_use(&scan, at, &mut items);
                    continue;
                }
                keyword if DEFINING_KEYWORDS.contains(&keyword) => {
                    // `const fn name` defines `name`, which the `fn` that follows reads.
                    let name = scan.ident(at + 1).filter(|name| {
                        keyword != "const" || !["fn", "unsafe", "async", "extern"].contains(name)
                    });
                    items.defined.extend(name.map(str::to_string));
                }
                "macro_rules" if scan.is_punct(at + 1, b'!') => {
                    items.defined.extend(scan.ident(at + 2).map(str::to_string));
                }
                _ => {}
            },
            _ => {}
        }
        at += 1;
    }
    items
}

/// Record the child module whose `mod` keyword is at token `at`, and note it as the open child when it has an
/// inline body.
fn record_child_module(
    scan: &Scan<'_>,
    items: &mut ModuleItems,
    open_child: &mut Option<usize>,
    at: usize,
) {
    if let Some(name) = scan.ident(at + 1) {
        let body = scan
            .tokens
            .get(at + 2)
            .filter(|_| scan.is_punct(at + 2, b'{'))
            .map(|opens| opens.end..opens.end);
        if body.is_some() {
            *open_child = Some(items.children.len());
        }
        let literal = path_attribute_before(scan, at);
        items.children.push(ChildModule {
            name: name.to_string(),
            body,
            // Plain `pub`: a `pub(…)` writes `)` right before the keyword.
            is_public: at > 0 && scan.ident(at - 1) == Some("pub"),
            path: literal
                .clone()
                .and_then(|span| string_literal_value(&scan.text[span])),
            path_literal: literal,
            declared_at: visibility_span(scan, at)
                .map_or(scan.tokens[at].start, |visibility| visibility.start),
        });
    }
}

/// The span of the value of a `#[path = "…"]` attribute attached to the item whose `mod` keyword is at
/// token `at`, read from the raw text between the `=` and the `]` the tokens delimit.
///
/// The scan masks literals and comments, so the attribute groups before the keyword are visible in
/// the tokens while their string values are not: the walk goes backwards over the item's `#[…]`
/// groups — a masked string contributes no tokens — until the token before a group is not another
/// group's `]`, which is where the previous item ends. A value holding `"` or `]`, an escape
/// sequence, and a `#[cfg_attr(…, path = …)]` spelling are outside what a module declaration here
/// writes: the first is refused (no value read), the last is left unread, and the module resolves
/// by name or the move is refused as it was before.
fn path_attribute_before(scan: &Scan<'_>, at: usize) -> Option<Range<usize>> {
    let mut cursor = at;
    loop {
        cursor = cursor.checked_sub(1)?;
        if !scan.is_punct(cursor, b']') {
            return None; // the previous item ends here; nothing is attached to this one
        }
        let close = cursor;
        let mut depth = 0usize;
        loop {
            cursor = cursor.checked_sub(1)?;
            if scan.is_punct(cursor, b']') {
                depth += 1;
            } else if scan.is_punct(cursor, b'[') {
                if depth == 0 {
                    break;
                }
                depth -= 1;
            }
        }
        cursor = cursor.checked_sub(1)?;
        if !scan.is_punct(cursor, b'#') {
            return None;
        }
        let open = cursor + 1;
        if scan.ident(open + 1) == Some("path") && scan.is_punct(open + 2, b'=') {
            let from = scan.tokens[open + 2].end;
            let written = &scan.text[from..scan.tokens[close].start];
            let start = from + written.len() - written.trim_start().len();
            return Some(start..start + written.trim().len());
        }
    }
}

/// The value of the string literal `literal`, plain or raw, as a path attribute writes it.
fn string_literal_value(literal: &str) -> Option<String> {
    literal
        .strip_prefix("r#\"")
        .and_then(|rest| rest.strip_suffix("\"#"))
        .or_else(|| {
            literal
                .strip_prefix("r\"")
                .and_then(|rest| rest.strip_suffix('"'))
        })
        .or_else(|| {
            literal
                .strip_prefix('"')
                .and_then(|rest| rest.strip_suffix('"'))
        })
        .map(str::to_string)
}

/// Read the top-level `use` item whose keyword is at token `at` into `items`, each leaf stamped with
/// the item's visibility, and return the index of the token after it.
fn read_use(scan: &Scan<'_>, at: usize, items: &mut ModuleItems) -> usize {
    let visibility = visibility_before(scan, at);
    let first = items.uses.len();
    let mut cursor = at + 1;
    scan.use_tree(&mut cursor, Vec::new(), &mut items.uses);
    for leaf in &mut items.uses[first..] {
        leaf.visibility.clone_from(&visibility);
    }
    scan.statement_end(cursor) + 1
}

/// The `pub`, `pub(crate)` or `pub(in …)` text written right before the keyword at token `at`, as
/// written; `None` for an item with no visibility.
fn visibility_before(scan: &Scan<'_>, at: usize) -> Option<String> {
    visibility_span(scan, at).map(|span| scan.text[span].to_string())
}

/// The span of the visibility in front of the keyword at token `at`, when it has one.
fn visibility_span(scan: &Scan<'_>, at: usize) -> Option<Range<usize>> {
    let first = match at.checked_sub(1)? {
        closing if scan.is_punct(closing, b')') => (0..closing)
            .rev()
            .find(|index| scan.is_punct(*index, b'('))?
            .checked_sub(1)?,
        keyword => keyword,
    };
    (scan.ident(first) == Some("pub"))
        .then(|| scan.tokens[first].start..scan.tokens[at - 1].end)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The visibility of every leaf `text`'s top-level `use` items bind, in source order.
    fn visibilities_of(text: &str) -> Vec<(String, Option<String>)> {
        items_of_module(text)
            .uses
            .into_iter()
            .map(|leaf| (leaf.segments.join("::"), leaf.visibility))
            .collect()
    }

    fn leaf(path: &str, visibility: Option<&str>) -> (String, Option<String>) {
        (path.to_string(), visibility.map(str::to_string))
    }

    #[test]
    fn a_top_level_use_records_its_visibility_on_every_leaf() {
        // Given a module with a public, a crate-wide grouped, a restricted and a private `use`
        let text = concat!(
            "pub use kernel::util;\n",
            "pub(crate) use crate::a::{b, c};\n",
            "pub(in crate::x) use crate::y::Z;\n",
            "use crate::types::Config;\n",
        );

        // When its top level is read
        let read = visibilities_of(text);

        // Then each leaf carries the visibility of the item that holds it, a private one none
        assert_eq!(
            read,
            vec![
                leaf("kernel::util", Some("pub")),
                leaf("crate::a::b", Some("pub(crate)")),
                leaf("crate::a::c", Some("pub(crate)")),
                leaf("crate::y::Z", Some("pub(in crate::x)")),
                leaf("crate::types::Config", None),
            ]
        );
    }
}
