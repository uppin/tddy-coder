//! Pathspecs: the paths a command was asked to act on, written relative to the working directory.
//! Plain paths and `*`/`?`/`[…]` globs are supported; pathspec magic (`:(…)`, `:/`, `:!`) is refused.

use crate::fail::{Fail, R};
use crate::paths::{normalize, slash};
use crate::repo::Repo;
use crate::wildmatch::fnmatch;

struct Spec {
    /// Relative to the work tree's top; empty for the whole tree.
    text: String,
    glob: bool,
    /// The argument as the user wrote it, for error messages.
    raw: String,
}

pub struct Pathspec {
    specs: Vec<Spec>,
}

impl Pathspec {
    pub fn parse(repo: &Repo, args: &[String]) -> R<Pathspec> {
        let work_tree = repo.work_tree()?;
        let mut specs = Vec::new();
        for arg in args {
            if arg.starts_with(':') {
                return Err(Fail::refuse(format!(
                    "pathspec magic `{arg}` is not in the contract"
                )));
            }
            let absolute = if std::path::Path::new(arg).is_absolute() {
                normalize(std::path::Path::new(arg))
            } else {
                normalize(&repo.cwd.join(arg))
            };
            let relative = absolute.strip_prefix(work_tree).map_err(|_| {
                Fail::fatal(format!(
                    "{arg}: '{arg}' is outside repository at '{}'",
                    work_tree.display()
                ))
            })?;
            specs.push(Spec {
                text: slash(relative),
                glob: arg.contains(['*', '?', '[']),
                raw: arg.clone(),
            });
        }
        Ok(Pathspec { specs })
    }

    fn spec_matches(spec: &Spec, path: &str) -> bool {
        if spec.text.is_empty() {
            return true;
        }
        if spec.glob {
            return std::iter::successors(Some(path), |p| p.rsplit_once('/').map(|(head, _)| head))
                .any(|p| fnmatch(&spec.text, p, false));
        }
        path == spec.text
            || path
                .strip_prefix(&spec.text)
                .is_some_and(|rest| rest.starts_with('/'))
    }

    /// Matches everything; for bare repositories, which have no work tree to resolve against.
    pub fn match_all() -> Pathspec {
        Pathspec { specs: Vec::new() }
    }

    /// Whether `path` (a file, from the work tree's top) is selected; everything is, when empty.
    pub fn matches(&self, path: &str) -> bool {
        self.specs.is_empty() || self.specs.iter().any(|s| Self::spec_matches(s, path))
    }

    /// The arguments that select none of `paths`.
    pub fn unmatched<'a>(&'a self, paths: &[&str]) -> Vec<&'a str> {
        self.specs
            .iter()
            .filter(|s| !paths.iter().any(|p| Self::spec_matches(s, p)))
            .map(|s| s.raw.as_str())
            .collect()
    }
}
