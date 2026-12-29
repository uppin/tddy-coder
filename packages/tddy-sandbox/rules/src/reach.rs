//! The walk's answer about one worktree, for the reader — as a value.
//!
//! The reader is handed a caller-supplied path and has to answer "may this be served?" exactly as
//! the walk answered "may this be listed?". Asking the walk itself — rather than re-deriving the
//! link rule, the git gate and the read-as exclusion beside it — is what keeps the two agreeing.
//! The traversal that builds this answer is the implementation's (`tddy-sandbox`'s
//! `context_reach_on`); the value and its two questions are the shared rule.

use crate::context::normalize_context_path;
use crate::links::ContextLink;
use std::collections::BTreeMap;
use std::path::Path;

/// What the walk of a worktree lists: the links that travel, and every ordinary file the manifest
/// lists with the root-relative path its bytes are read from.
#[derive(Debug, Clone, Default)]
pub struct ContextReach {
    links: Vec<ContextLink>,
    files: BTreeMap<String, String>,
}

/// The root-relative, `/`-separated spelling of `path` under `root`, or `None` when it is not
/// under it. Shared with the walk rather than re-derived beside it, so the reader and the walk
/// cannot disagree about the name a file is served under.
pub fn root_relative(path: &Path, root: &Path) -> Option<String> {
    let rel = path.strip_prefix(root).ok()?;
    let joined = rel
        .components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/");
    (!joined.is_empty()).then_some(joined)
}

impl ContextReach {
    /// The walk's answer, assembled by the implementation's traversal.
    pub fn of(links: Vec<ContextLink>, files: BTreeMap<String, String>) -> Self {
        Self { links, files }
    }

    /// The links that travel, as [`is_withheld_through_a_link`] expects them.
    pub fn links(&self) -> &[ContextLink] {
        &self.links
    }

    /// Whether the walk lists `rel_path` as an ordinary file whose bytes are read from `read_from`
    /// — itself for a plain or pulled-in file, the target for a followed preamble link.
    pub fn lists_file(&self, rel_path: &str, read_from: &str) -> bool {
        let (Some(path), Some(read_from)) = (
            normalize_context_path(rel_path),
            normalize_context_path(read_from),
        ) else {
            return false;
        };
        self.files.get(&path) == Some(&read_from)
    }
}
