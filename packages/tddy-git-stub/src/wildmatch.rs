//! Shell-style patterns: `*`, `?`, `[set]` and `\` escapes, as `fnmatch` and `.gitignore` use them.

/// Whether `pattern` matches all of `text`. With `pathname`, `*`, `?` and `[…]` never match `/`.
pub fn fnmatch(pattern: &str, text: &str, pathname: bool) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let text: Vec<char> = text.chars().collect();
    matches(&pattern, &text, pathname)
}

fn matches(p: &[char], t: &[char], pathname: bool) -> bool {
    let Some((&first, rest)) = p.split_first() else {
        return t.is_empty();
    };
    match first {
        '*' => {
            let collapsed = rest.iter().position(|c| *c != '*').unwrap_or(rest.len());
            let rest = &rest[collapsed..];
            (0..=t.len())
                .take_while(|i| *i == 0 || !(pathname && t[i - 1] == '/'))
                .any(|i| matches(rest, &t[i..], pathname))
        }
        '?' => match t.split_first() {
            Some((c, tail)) if !(pathname && *c == '/') => matches(rest, tail, pathname),
            _ => false,
        },
        '[' => match (t.split_first(), parse_set(rest)) {
            (Some((c, tail)), Some((set, after))) if !(pathname && *c == '/') => {
                set.contains(*c) && matches(after, tail, pathname)
            }
            _ => false,
        },
        '\\' if !rest.is_empty() => match t.split_first() {
            Some((c, tail)) => *c == rest[0] && matches(&rest[1..], tail, pathname),
            None => false,
        },
        literal => match t.split_first() {
            Some((c, tail)) => *c == literal && matches(rest, tail, pathname),
            None => false,
        },
    }
}

struct Set {
    negated: bool,
    items: Vec<(char, char)>,
}

impl Set {
    fn contains(&self, c: char) -> bool {
        self.items.iter().any(|(lo, hi)| *lo <= c && c <= *hi) != self.negated
    }
}

/// The set after an opening `[`, and the pattern after its closing `]`.
fn parse_set(p: &[char]) -> Option<(Set, &[char])> {
    let mut i = 0;
    let negated = matches!(p.first(), Some('!' | '^'));
    if negated {
        i += 1;
    }
    let mut items = Vec::new();
    let start = i;
    while i < p.len() {
        if p[i] == ']' && i > start {
            return Some((Set { negated, items }, &p[i + 1..]));
        }
        let lo = p[i];
        if p.get(i + 1) == Some(&'-') && p.get(i + 2).is_some_and(|c| *c != ']') {
            items.push((lo, p[i + 2]));
            i += 3;
        } else {
            items.push((lo, lo));
            i += 1;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn star_stays_inside_a_path_segment_when_asked() {
        // Given / When / Then
        assert!(fnmatch("*.log", "a.log", true));
        assert!(!fnmatch("*.log", "d/a.log", true));
        assert!(fnmatch("*.log", "d/a.log", false));
    }

    #[test]
    fn sets_and_escapes_match() {
        // Given / When / Then
        assert!(fnmatch("[a-c]x", "bx", false));
        assert!(!fnmatch("[!a-c]x", "bx", false));
        assert!(fnmatch("a\\*b", "a*b", false));
        assert!(!fnmatch("a\\*b", "axb", false));
        assert!(fnmatch("?.rs", "a.rs", true));
    }
}
