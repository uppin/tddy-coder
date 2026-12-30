//! The co-located source of a context directory's bytes: the worktree beside it.

use crate::context_files::{read_context_file_bytes_on, read_context_file_bytes_within_on};
use crate::context_sync::ContextSource;
use std::path::PathBuf;
use std::sync::PoisonError;
use tddy_git_exec_contract::GitProgram;
use tddy_rpc::Status;
use tddy_sandbox_api::api::{ContextManifest, ContextReach};

/// The co-located half's source: the worktree beside the agent, read directly.
///
/// No RPC is issued at all — the manifest and the bytes come off the same filesystem the agent's
/// daemon already owns. It goes through the same [`crate::context_files`] reader the remote half is
/// served by, so the allow-list is enforced once, in one place, for both.
///
/// `max_bytes` is the host's configured `max_attachment_bytes`, passed in rather than compiled in.
/// It is what the *serving* daemon applies before the first frame of a remote read leaves it, so a
/// constant here that merely happened to equal the shipped default would give the two halves
/// different caps the moment an operator tuned theirs — and this module's whole claim is that a
/// session whose worktree is local cannot get a different sync than one whose worktree is a hop
/// away.
pub struct LocalWorktreeSource {
    git: GitProgram,
    worktree_root: PathBuf,
    globs: Vec<String>,
    guidance_files: Vec<std::path::PathBuf>,
    max_bytes: u64,
    /// The filesystem port the manifest and reads go through.
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    /// The context tree the manifest, reach and reads are walked with, injected by the wiring.
    tree: std::sync::Arc<dyn tddy_sandbox_api::api::ContextTree>,
    /// The walk the last manifest was taken with, which that tick's reads are answered from.
    ///
    /// A tick is one manifest and then a read per path it fetches. Answering each read with a
    /// fresh walk — and, where links travel, a `git check-ignore` — made a tick cost one walk per
    /// file; and a read is only correct if it reaches what the manifest it serves reached, which a
    /// later walk of a worktree still being edited need not. `None` until the first manifest, when a
    /// read walks for itself.
    reach: std::sync::Mutex<Option<ContextReach>>,
}

impl LocalWorktreeSource {
    pub fn new(
        git: GitProgram,
        worktree_root: PathBuf,
        globs: Vec<String>,
        guidance_files: Vec<std::path::PathBuf>,
        max_bytes: u64,
        fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
        tree: std::sync::Arc<dyn tddy_sandbox_api::api::ContextTree>,
    ) -> Self {
        Self {
            git,
            fs,
            tree,
            worktree_root,
            globs,
            guidance_files,
            max_bytes,
            reach: std::sync::Mutex::new(None),
        }
    }

    fn held_reach(&self) -> std::sync::MutexGuard<'_, Option<ContextReach>> {
        // A poisoned lock held a walk taken before some other thread panicked, which is as good an
        // answer as it was then; it is replaced by the next manifest either way.
        self.reach.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl ContextSource for LocalWorktreeSource {
    fn manifest(&self) -> Result<ContextManifest, Status> {
        let failed = |e: String| {
            log::error!(
                "context_sync: manifest of {:?} failed: {e}",
                self.worktree_root
            );
            Status::internal(format!("failed to read local context manifest: {e}"))
        };
        let manifest = self
            .tree
            .manifest(
                &self.git,
                self.fs.as_ref(),
                &self.worktree_root,
                &self.globs.iter().map(String::as_str).collect::<Vec<_>>(),
                &self.guidance_files,
                self.max_bytes,
            )
            .map_err(|e| failed(format!("{e:#}")))?;
        let reach = self
            .tree
            .reach(
                &self.git,
                self.fs.as_ref(),
                &self.worktree_root,
                &self.globs.iter().map(String::as_str).collect::<Vec<_>>(),
                &self.guidance_files,
            )
            .map_err(|e| failed(format!("{e:#}")))?;
        *self.held_reach() = Some(reach);
        Ok(manifest)
    }

    fn read(&self, rel_path: &str) -> Result<Vec<u8>, Status> {
        match self.held_reach().as_ref() {
            Some(reach) => read_context_file_bytes_within_on(
                &self.git,
                self.fs.as_ref(),
                self.tree.as_ref(),
                &self.worktree_root,
                rel_path,
                &self.globs.iter().map(String::as_str).collect::<Vec<_>>(),
                &self.guidance_files,
                self.max_bytes,
                reach,
            ),
            None => read_context_file_bytes_on(
                &self.git,
                self.fs.as_ref(),
                self.tree.as_ref(),
                &self.worktree_root,
                rel_path,
                tddy_sandbox_api::api::ContextAllowList {
                    globs: &self.globs.iter().map(String::as_str).collect::<Vec<_>>(),
                    guidance_files: &self.guidance_files,
                },
                self.max_bytes,
            ),
        }
    }
}
