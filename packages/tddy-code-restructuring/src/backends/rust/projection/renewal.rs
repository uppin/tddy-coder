//! Starting a server that knows what the workspace is, before an operation that follows one which
//! changed what is built.
//!
//! cargo's server watches `Cargo.toml` and reloads by itself. A Bazel workspace's server was handed a
//! description of the tree when it started, so a crate or a dependency an earlier operation added is
//! not in it. It is replaced by one handed a new description: loading it into the running server
//! would take as long, and leave all it had analysed of the old one in memory for the rest of the run.

use std::path::Path;
use std::time::Instant;

use crate::backends::rust::chatter::ServerChatter;
use crate::backends::rust::{RustBackend, WaitStage, Waiting};
use crate::edit::{FileEdit, WorkspaceEdit};
use crate::registry::Workspace;
use crate::rust_build::{BUILD_FILES, MODULE_FILE};
use crate::Result;

/// The directories whose `.rs` files are each the root of a crate of their own.
const CRATE_ROOT_DIRECTORIES: [&str; 4] = ["tests", "benches", "examples", "bin"];

/// Whether applying `edit` can change which crates the workspace has, or what they depend on: a
/// change to a file that says so, or a file that is a crate's root by where it sits.
pub(super) fn changes_what_is_built(edit: &WorkspaceEdit) -> bool {
    edit.changes.iter().any(|change| match change {
        FileEdit::Change { path, .. } => describes_a_build(path),
        FileEdit::Create { path } => describes_a_build(path) || is_a_crate_root(path),
        FileEdit::Rename { from, to } => [from, to]
            .iter()
            .any(|path| describes_a_build(path) || is_a_crate_root(path)),
    })
}

fn describes_a_build(path: &str) -> bool {
    Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| {
            matches!(name, "Cargo.toml" | "Cargo.lock" | MODULE_FILE)
                || BUILD_FILES.contains(&name)
                || name.ends_with(".bzl")
        })
}

fn is_a_crate_root(path: &str) -> bool {
    let path = Path::new(path);
    if path.extension().is_none_or(|extension| extension != "rs") {
        return false;
    }
    let directory = path
        .parent()
        .and_then(Path::file_name)
        .and_then(|name| name.to_str());
    path.file_name()
        .is_some_and(|name| name == "lib.rs" || name == "main.rs")
        || directory.is_some_and(|directory| CRATE_ROOT_DIRECTORIES.contains(&directory))
}

impl RustBackend {
    /// Where an earlier operation changed what is built, go on with a fresh server that was told so.
    /// It loads the workspace as the run's first server did, in the operation's own warm-up.
    ///
    /// Nothing is done in a rehearsal: what it resolves is never written, so there is nothing new to
    /// describe. Nor for a server whose settings no workspace changes, which is cargo's.
    pub(super) fn renew_the_server(&mut self, workspace: &Workspace<'_>) -> Result<()> {
        if !self.projection.renewal_due || !workspace.overlay.is_empty() {
            return Ok(());
        }
        let Some(bridge) = &self.bridge else {
            return Ok(());
        };
        let mut waiting = Waiting::begin(
            WaitStage::renewing_the_server(),
            self.wait_heartbeat,
            Instant::now(),
        );
        let fresh = bridge.renew(|| self.beat(&mut waiting, Instant::now()))?;
        if let (Some(fresh), Some(bridge)) = (fresh, &mut self.bridge) {
            bridge.now_over(fresh);
            // What the old server said of its load, and what was known of it, is not the new one's.
            self.chatter = ServerChatter::default();
            self.indexed = false;
            (self.progress)(
                "an earlier operation changed what is built: going on with a fresh rust-analyzer, \
                 which reads the workspace as it is now",
            );
        }
        self.projection.renewal_due = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_change_to(path: &str) -> WorkspaceEdit {
        WorkspaceEdit {
            changes: vec![FileEdit::Change {
                path: path.to_string(),
                edits: Vec::new(),
            }],
        }
    }

    fn a_new_file(path: &str) -> WorkspaceEdit {
        WorkspaceEdit {
            changes: vec![FileEdit::Create {
                path: path.to_string(),
            }],
        }
    }

    #[test]
    fn a_change_to_a_build_file_changes_what_is_built() {
        for path in [
            "packages/a/BUILD.bazel",
            "BUILD",
            "MODULE.bazel",
            "bazel/rust.bzl",
            "packages/a/Cargo.toml",
        ] {
            assert!(changes_what_is_built(&a_change_to(path)), "{path}");
        }
    }

    #[test]
    fn a_file_that_is_a_crate_root_by_where_it_sits_changes_what_is_built() {
        for path in [
            "packages/a/tests/golden.rs",
            "packages/a/src/bin/tool.rs",
            "packages/b/src/lib.rs",
        ] {
            assert!(changes_what_is_built(&a_new_file(path)), "{path}");
        }
    }

    #[test]
    fn a_new_module_and_an_edited_source_file_leave_what_is_built_alone() {
        assert!(!changes_what_is_built(&a_new_file(
            "packages/a/src/seam.rs"
        )));
        assert!(!changes_what_is_built(&a_change_to(
            "packages/a/src/lib.rs"
        )));
    }
}
