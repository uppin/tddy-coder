//! Telling the server what the workspace is again, before an operation that follows one which
//! changed what is built.
//!
//! cargo's server watches `Cargo.toml` and reloads by itself. A Bazel workspace's server was handed a
//! description of the tree when it started, so a crate or a dependency an earlier operation added is
//! not in it until it is handed a new one.

use std::path::Path;
use std::time::Instant;

use serde_json::{json, Value};

use crate::backends::rust::{uri_of, RustBackend, WaitStage, Waiting};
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
    /// Where an earlier operation changed what is built, give the server the workspace's new
    /// description and wait until it has loaded it.
    ///
    /// Nothing is done in a rehearsal: what it resolves is never written, so there is nothing new to
    /// describe. Nor for a server whose settings no workspace changes, which is cargo's.
    pub(super) fn redescribe_the_workspace(&mut self, workspace: &Workspace<'_>) -> Result<()> {
        if !self.projection.redescription_due || !workspace.overlay.is_empty() {
            return Ok(());
        }
        let Some(bridge) = &self.bridge else {
            return Ok(());
        };
        let mut waiting = Waiting::begin(
            WaitStage::describing_the_workspace_again(),
            self.wait_heartbeat,
            Instant::now(),
        );
        let told = bridge.describe_root_again(|| self.beat(&mut waiting, Instant::now()))?;
        if told {
            (self.progress)(
                "an earlier operation changed what is built: rust-analyzer is given the workspace's \
                 new description",
            );
            self.wait_for_the_new_description(&uri_of(workspace.root))?;
        }
        self.projection.redescription_due = false;
        Ok(())
    }

    /// Wait until the server, just given a new description, is no longer loading it.
    fn wait_for_the_new_description(&mut self, root: &str) -> Result<()> {
        // What was known of the old description says nothing of the new one.
        self.indexed = false;
        let started = Instant::now();
        let mut waiting = Waiting::begin(
            WaitStage::loading_the_new_description(),
            self.wait_heartbeat,
            started,
        );
        loop {
            // Any request will do: the server reads it after its new settings, so by the time it is
            // answered the server has said whether it is loading.
            self.request_settled("rust-analyzer/analyzerStatus", json!({}))?;
            if !self.chatter.loading() {
                return self.refuse_degraded_index();
            }
            if !self.keep_waiting_unless_stalled(&mut waiting, root, &Value::Null)? {
                return Err(self.incomplete_index(waiting.stage(), started.elapsed()));
            }
        }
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
