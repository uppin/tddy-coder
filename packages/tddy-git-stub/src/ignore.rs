//! `.gitignore` and `.git/info/exclude`: the rules and their precedence. The user's global ignore
//! file (`core.excludesFile`) is never read.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use crate::fail::{Fail, R};
use crate::repo::Repo;
use crate::wildmatch::fnmatch;

struct Rule {
    pattern: String,
    negated: bool,
    dir_only: bool,
    /// Contains a slash: matched against the path below its directory, not the file name.
    anchored: bool,
}

fn parse_rules(text: &str) -> Vec<Rule> {
    let mut rules = Vec::new();
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        // Trailing spaces are dropped unless escaped.
        let trimmed = line.trim_end_matches(' ');
        let line = if trimmed.ends_with('\\') {
            line
        } else {
            trimmed
        };
        let (negated, line) = match line.strip_prefix('!') {
            Some(rest) => (true, rest),
            None => (false, line),
        };
        // A leading backslash escapes a literal `#` or `!`.
        let line = line
            .strip_prefix('\\')
            .filter(|rest| rest.starts_with(['#', '!']))
            .unwrap_or(line);
        let (dir_only, line) = match line.strip_suffix('/') {
            Some(rest) => (true, rest),
            None => (false, line),
        };
        if line.is_empty() {
            continue;
        }
        let anchored = line.contains('/');
        rules.push(Rule {
            pattern: line.strip_prefix('/').unwrap_or(line).to_string(),
            negated,
            dir_only,
            anchored,
        });
    }
    rules
}

impl Rule {
    /// Whether the rule matches `rel`, a path below the rule's own directory.
    fn matches(&self, rel: &str, is_dir: bool) -> bool {
        if self.dir_only && !is_dir {
            return false;
        }
        if !self.anchored {
            let name = rel.rsplit('/').next().unwrap_or(rel);
            return fnmatch(&self.pattern, name, true);
        }
        let pattern: Vec<&str> = self.pattern.split('/').collect();
        let path: Vec<&str> = rel.split('/').collect();
        match_segments(&pattern, &path)
    }
}

fn match_segments(pattern: &[&str], path: &[&str]) -> bool {
    match pattern.split_first() {
        None => path.is_empty(),
        Some((&"**", rest)) => (0..=path.len()).any(|skip| match_segments(rest, &path[skip..])),
        Some((segment, rest)) => match path.split_first() {
            Some((name, tail)) => fnmatch(segment, name, true) && match_segments(rest, tail),
            None => false,
        },
    }
}

/// The ignore rules of one work tree.
pub struct Ignore {
    work_tree: PathBuf,
    exclude: Vec<Rule>,
    /// `.gitignore` rules by directory (`""` is the top), read on first use.
    per_dir: RefCell<HashMap<String, Vec<Rule>>>,
}

impl Ignore {
    pub fn new(repo: &Repo) -> Ignore {
        let exclude = fs::read_to_string(repo.common_dir.join("info").join("exclude"))
            .map(|text| parse_rules(&text))
            .unwrap_or_default();
        Ignore {
            work_tree: repo.work_tree.clone().unwrap_or_default(),
            exclude,
            per_dir: RefCell::new(HashMap::new()),
        }
    }

    /// Also apply the patterns of `file` (`--exclude-from`), as one more exclude source.
    pub fn with_exclude_file(mut self, file: &std::path::Path) -> R<Ignore> {
        let text = fs::read_to_string(file)
            .map_err(|_| Fail::fatal(format!("cannot open '{}'", file.display())))?;
        self.exclude.extend(parse_rules(&text));
        Ok(self)
    }

    /// Whether `rel` (a path from the work tree's top) is ignored, given it is not tracked.
    pub fn is_ignored(&self, rel: &str, is_dir: bool) -> bool {
        let parts: Vec<&str> = rel.split('/').collect();
        for i in 1..parts.len() {
            if self.verdict(&parts[..i].join("/"), true) == Some(true) {
                return true;
            }
        }
        self.verdict(rel, is_dir) == Some(true)
    }

    /// `Some(ignored)` from the last rule that matches, `None` when none does.
    fn verdict(&self, rel: &str, is_dir: bool) -> Option<bool> {
        let mut verdict = None;
        for rule in &self.exclude {
            if rule.matches(rel, is_dir) {
                verdict = Some(!rule.negated);
            }
        }
        let mut dirs: Vec<&str> = vec![""];
        let mut end = 0;
        for part in rel.split('/').take(rel.split('/').count() - 1) {
            end += part.len() + usize::from(end > 0);
            dirs.push(&rel[..end]);
        }
        for dir in dirs {
            self.ensure_loaded(dir);
            let loaded = self.per_dir.borrow();
            let below = if dir.is_empty() {
                rel
            } else {
                &rel[dir.len() + 1..]
            };
            for rule in &loaded[dir] {
                if rule.matches(below, is_dir) {
                    verdict = Some(!rule.negated);
                }
            }
        }
        verdict
    }

    fn ensure_loaded(&self, dir: &str) {
        if self.per_dir.borrow().contains_key(dir) {
            return;
        }
        let path = self.work_tree.join(dir).join(".gitignore");
        let rules = fs::read_to_string(path)
            .map(|text| parse_rules(&text))
            .unwrap_or_default();
        self.per_dir.borrow_mut().insert(dir.to_string(), rules);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ignore_with(files: &[(&str, &str)]) -> (tempfile::TempDir, Ignore) {
        let dir = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let full = dir.path().join(path);
            fs::create_dir_all(full.parent().unwrap()).unwrap();
            fs::write(full, text).unwrap();
        }
        let ignore = Ignore {
            work_tree: dir.path().to_path_buf(),
            exclude: Vec::new(),
            per_dir: RefCell::new(HashMap::new()),
        };
        (dir, ignore)
    }

    #[test]
    fn a_name_pattern_matches_at_any_depth() {
        // Given
        let (_dir, ignore) = ignore_with(&[(".gitignore", "*.log\ntarget/\n")]);
        // When / Then
        assert!(ignore.is_ignored("a.log", false));
        assert!(ignore.is_ignored("d/e/a.log", false));
        assert!(ignore.is_ignored("target", true));
        assert!(!ignore.is_ignored("target", false));
        assert!(ignore.is_ignored("target/x/y.rs", false));
        assert!(!ignore.is_ignored("a.txt", false));
    }

    #[test]
    fn a_later_negation_re_includes_and_an_anchored_pattern_is_relative_to_its_file() {
        // Given
        let (_dir, ignore) = ignore_with(&[
            (".gitignore", "*.log\n!keep.log\n/build\n"),
            ("sub/.gitignore", "/only-here\n"),
        ]);
        // When / Then
        assert!(!ignore.is_ignored("keep.log", false));
        assert!(ignore.is_ignored("build", true));
        assert!(!ignore.is_ignored("d/build", true));
        assert!(ignore.is_ignored("sub/only-here", false));
        assert!(!ignore.is_ignored("only-here", false));
    }

    #[test]
    fn double_star_spans_directories() {
        // Given
        let (_dir, ignore) = ignore_with(&[(".gitignore", "a/**/z\n")]);
        // When / Then
        assert!(ignore.is_ignored("a/z", false));
        assert!(ignore.is_ignored("a/b/c/z", false));
        assert!(!ignore.is_ignored("b/a/z", false));
    }
}
